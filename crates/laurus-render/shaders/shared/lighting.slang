module lighting;

import generated.colour;
import shared.drawing;
import shared.dome;
import shared.boxed;
import shared.chance;
import shared.fog;
import shared.haze;
import shared.overcast;
import shared.viewed;
import shared.scattering;
import shared.shape;
import shared.shedding;
import shared.things;
import shared.wanting;
import shared.wearing;
import shared.weathering;
import shared.world;

__include seeping;

static const uint BOUNCES_BEFORE_A_PATH_MAY_END = 1;
public static const float SHORT_OF_THE_LIGHT = 0.999;
static const float SO_SELDOM_IT_IS_LEFT_TO_THE_LIGHTS = 1e-3;
static const float NEAREST_LIGHT = 1e-4;
static const uint MOST_PASSED_FREELY = 12;
public static const uint NOT_CUT = 0xff;

public struct Light
{
    public uint source;
    public uint triangle;
};

[[vk::binding(5, 0)]] public RaytracingAccelerationStructure traced;
[[vk::binding(6, 0)]] public StructuredBuffer<Light> lights;
[[vk::binding(45, 0)]] public RWStructuredBuffer<uint> rayCounts;

[vk::constant_id(0)] const bool COUNTS_RAYS = false;
[vk::constant_id(2)] const bool KNOWS_ONE_WATER_AT_MOST = false;

static uint raysCast = 0;

void castsARay()
{
    if (COUNTS_RAYS)
    {
        raysCast += 1;
    }
}

public void tallysTheRays(uint2 pixel)
{
    if (COUNTS_RAYS && raysCast > 0)
    {
        InterlockedAdd(rayCounts[pixel.y * frame.size.x + pixel.x], raysCast);
        raysCast = 0;
    }
}

public static const float HARDLY_THERE = 1.0 / 255.0;
public static const uint NO_WATER = 0xffffffff;

public struct Struck
{
    public bool anything;
    public uint instance;
    public uint triangle;
    public float2 between;
    public float far;
};

public struct Offered
{
    public float3 toward;
    public float far;
    public float3 light;
    public float densityOfASpot;
    public bool hasAnArea;

    static Offered nothing()
    {
        Offered offered;

        offered.toward = float3(0.0, 1.0, 0.0);
        offered.far = 0.0;
        offered.light = 0.0;
        offered.densityOfASpot = 0.0;
        offered.hasAnArea = false;

        return offered;
    }
};

public Reach reachOf(float level)
{
    Reach reach;

    reach.over = 0.0;
    reach.under = 0.0;
    reach.level = max(level, 0.0);

    return reach;
}

public Laying layingAlong(Instance instance, Struck hit, Reached reached, float width, float3 along)
{
    float across = width / max(abs(dot(reached.facing, along)), 0.1);
    Laying laying = Laying.onATriangle(
        instance,
        hit.triangle,
        hit.between,
        reached.at,
        reachOf(levelAt(reached, width, along)));

    laying.metresAcross = max(across / sqrt(reached.area), 0.0);

    return laying;
}

public float levelAt(Reached reached, float width, float3 along)
{
    return reached.texelsAcross * width / max(abs(dot(reached.facing, along)), 0.1);
}

public bool isPassedBy(uint instance, uint triangle, float2 between, float width, float chance)
{
    Instance held = instances[instance];
    Material material = materials[held.material];

    if ((material.flags & (CUT_BELOW | CUT_BY_CHANCE)) == 0)
    {
        return false;
    }

    if (CODES_CUT && isCutByCode(material))
    {
        return alphaMetByCode(instance, triangle, between) <= chance;
    }

    uint3 corners = cornersOf(held, triangle);
    float2 at = textureAt(held, corners.x) * (1.0 - between.x - between.y)
        + textureAt(held, corners.y) * between.x
        + textureAt(held, corners.z) * between.y;

    material = tinted(material, held, triangle, between);

    return isCutAway(material, at, reachOf(width), chance);
}

public Struck struck(float3 from, float3 along, float width, inout Chance chance)
{
    return struckFrom<false>(from, along, 0.0, chance);
}

public Struck struckByWhatIsThereAtAll(float3 from, float3 along, float nearest, inout Chance chance)
{
    return struckFrom<true>(from, along, nearest, chance);
}

Struck committedTo(RayQuery<RAY_FLAG_NONE> query)
{
    Struck result;

    result.anything = query.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
    result.instance = query.CommittedInstanceID();
    result.triangle = query.CommittedPrimitiveIndex();
    result.between = query.CommittedTriangleBarycentrics();
    result.far = query.CommittedRayT();

    return result;
}

Struck struckFrom<let BLENDS_ARE_WHOLE : bool>(float3 from, float3 along, float nearest, inout Chance chance)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;

    ray.Origin = from;
    ray.Direction = along;
    ray.TMin = nearest;
    ray.TMax = WITHOUT_END;

    castsARay();
    query.TraceRayInline(traced, RAY_FLAG_NONE, NOT_CUT, ray);

    while (query.Proceed())
    {
        if (query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE
            && !isPassedBy(
                query.CandidateInstanceID(),
                query.CandidatePrimitiveIndex(),
                query.CandidateTriangleBarycentrics(),
                0.0,
                BLENDS_ARE_WHOLE ? HARDLY_THERE : chance.one()))
        {
            query.CommitNonOpaqueTriangleHit();
        }
    }

    return committedTo(query);
}

static const float WATER_OVER_WATER_AT_MOST = 32.0;
static const uint LOOKED_AT_MOST = 13;
static const float PAST_A_FACE = 1e-4;

bool isOfWater(uint instance)
{
    return (materials[instances[instance].material].flags & WAVES) != 0;
}

bool isLeft(Struck hit, float3 along)
{
    Instance instance = instances[hit.instance];

    return dot(reachedIn(instance, triangleOf(instance, hit.triangle), hit.between).normal, along) > 0.0;
}

float past(float far)
{
    return far * (1.0 + PAST_A_FACE) + PAST_A_FACE;
}

Struck struckWithin(uint water, float3 from, float3 along, inout Chance chance)
{
    static const float3 UP = float3(0.0, 1.0, 0.0);

    Struck hit = {};
    float nearest = 0.0;
    bool looksUp = false;

    for (uint looked = 0; looked < LOOKED_AT_MOST; looked++)
    {
        Struck found = struckFrom<false>(
            looksUp ? from + along * hit.far : from,
            looksUp ? UP : along,
            looksUp ? PAST_A_FACE : nearest,
            chance);

        if (!looksUp)
        {
            hit = found;
        }

        if (KNOWS_ONE_WATER_AT_MOST
            || water == NO_WATER
            || !found.anything
            || (!looksUp && found.instance == water)
            || !isOfWater(found.instance))
        {
            break;
        }

        bool leaves = isLeft(found, looksUp ? UP : along);

        if (looksUp && !(leaves && found.far < WATER_OVER_WATER_AT_MOST))
        {
            break;
        }

        looksUp = !looksUp && leaves;
        nearest = looksUp ? nearest : past(hit.far);
    }

    return hit;
}

struct Dimmed
{
    float3 passed;
    float3 taken;
    float3 open;

    static Dimmed notAtAll()
    {
        Dimmed dimmed;

        dimmed.passed = 1.0;
        dimmed.taken = 0.0;
        dimmed.open = 0.0;

        return dimmed;
    }

    [mutating]
    void crosses(Material material, bool entering, float at)
    {
        passed *= material.transmission
            * ((material.flags & WAVES) != 0 ? float3(1.0) : saturate(material.colour.rgb));

        if ((material.flags & SOLID) == 0)
        {
            return;
        }

        float way = entering ? 1.0 : -1.0;

        passed *= 1.0 - ((material.flags & SPECULAR_AND_GLOSS) != 0 ? material.surface.g : material.reflects);
        taken -= material.absorbed * (way * at);
        open += material.absorbed * way;
    }

    [mutating]
    void crossesWhatIs(uint instance, uint triangle, float2 between, bool entering, float at)
    {
        Instance held = instances[instance];

        crosses(tinted(materials[held.material], held, triangle, between), entering, at);
    }

    float3 over(float far)
    {
        return passed * exp(-max(taken + max(open, 0.0) * far, 0.0));
    }
};

struct WatersCrossed
{
    uint first;
    uint other;
    float behind;
    float open;

    static WatersCrossed none()
    {
        WatersCrossed crossed;

        crossed.first = NO_WATER;
        crossed.other = NO_WATER;
        crossed.behind = 0.0;
        crossed.open = 0.0;

        return crossed;
    }

    [mutating]
    bool isWithinAnother(uint instance, bool entering, float at)
    {
        first = first == NO_WATER ? instance : first;

        if (instance == first)
        {
            return false;
        }

        other = instance;
        behind += entering ? -at : at;
        open += entering ? 1.0 : -1.0;

        return true;
    }

    float3 passed(float far)
    {
        if (other == NO_WATER)
        {
            return 1.0;
        }

        Material within = materials[instances[other].material];
        Dimmed dimmed = Dimmed.notAtAll();

        dimmed.crosses(within, true, 0.0);
        dimmed.taken = within.absorbed * behind;
        dimmed.open = within.absorbed * open;

        return dimmed.over(far);
    }
};

public float3 reachingThroughNothing(float3 from, float3 along, float far, inout Chance chance)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Dimmed dimmed = Dimmed.notAtAll();
    WatersCrossed waters = WatersCrossed.none();

    ray.Origin = from;
    ray.Direction = along;
    ray.TMin = 0.0;
    ray.TMax = far;

    castsARay();
    query.TraceRayInline(traced, RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH, NOT_CUT, ray);

    while (query.Proceed())
    {
        if (query.CandidateType() != CANDIDATE_NON_OPAQUE_TRIANGLE)
        {
            continue;
        }

        uint instance = query.CandidateInstanceID();
        Material material = materials[instances[instance].material];

        if (material.transmission > 0.0)
        {
            bool entering = query.CandidateTriangleFrontFace();
            float at = query.CandidateTriangleRayT();

            if (!KNOWS_ONE_WATER_AT_MOST
                && (material.flags & WAVES) != 0
                && waters.isWithinAnother(instance, entering, at))
            {
                continue;
            }

            dimmed.crossesWhatIs(
                instance,
                query.CandidatePrimitiveIndex(),
                query.CandidateTriangleBarycentrics(),
                entering,
                at);

            continue;
        }

        if (!isPassedBy(
            instance,
            query.CandidatePrimitiveIndex(),
            query.CandidateTriangleBarycentrics(),
            0.0,
            chance.one()))
        {
            query.CommitNonOpaqueTriangleHit();
        }
    }

    return query.CommittedStatus() == COMMITTED_TRIANGLE_HIT
        ? float3(0.0)
        : KNOWS_ONE_WATER_AT_MOST ? dimmed.over(far) : min(dimmed.over(far), waters.passed(far));
}

public struct Stained
{
    public float3 passed;
    public float first;
    public float last;
};

public Stained stainedAlong(float3 from, float3 along, float nearest, float far)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Dimmed dimmed = Dimmed.notAtAll();
    Stained stained;

    ray.Origin = from;
    ray.Direction = along;
    ray.TMin = nearest;
    ray.TMax = far;
    stained.first = WITHOUT_END;
    stained.last = 0.0;

    castsARay();
    query.TraceRayInline(traced, RAY_FLAG_CULL_OPAQUE, LETS_LIGHT_THROUGH, ray);

    while (query.Proceed())
    {
        if (query.CandidateType() != CANDIDATE_NON_OPAQUE_TRIANGLE)
        {
            continue;
        }

        float at = query.CandidateTriangleRayT();

        stained.first = min(stained.first, at);
        stained.last = max(stained.last, at);
        dimmed.crossesWhatIs(
            query.CandidateInstanceID(),
            query.CandidatePrimitiveIndex(),
            query.CandidateTriangleBarycentrics(),
            query.CandidateTriangleFrontFace(),
            at);
    }

    stained.passed = dimmed.over(far);

    return stained;
}

public float3 reaching(float3 from, float3 along, float far, inout Chance chance)
{
    return reachingThroughNothing(from, along, far, chance) * clearOver(from, along, far);
}

public float3 reachingTheLight(float3 from, float3 along, float far, inout Chance chance)
{
    return reaching(from, along, far * SHORT_OF_THE_LIGHT, chance) * passedOverTheAir(from, along, far);
}

struct Aimed
{
    float3 light;
    float3 from;
    float3 toward;
    float far;
    bool isAtAll;
    bool isAtTheSun;

    static Aimed atALight(float3 light, float3 from, float3 toward, float far)
    {
        Aimed aimed;

        aimed.light = light;
        aimed.from = from;
        aimed.toward = toward;
        aimed.far = far;
        aimed.isAtAll = true;
        aimed.isAtTheSun = false;

        return aimed;
    }

    static Aimed atTheSun(float3 light, float3 from, float3 toward)
    {
        Aimed aimed = atALight(light, from, toward, WITHOUT_END);

        aimed.isAtTheSun = true;

        return aimed;
    }

    static Aimed atNothing()
    {
        Aimed aimed = atALight(0.0, 0.0, float3(0.0, 1.0, 0.0), 0.0);

        aimed.isAtAll = false;

        return aimed;
    }

    float3 reached(inout Chance chance)
    {
        if (!isAtAll)
        {
            return 0.0;
        }

        float3 clear = reaching(from, toward, isAtTheSun ? far : far * SHORT_OF_THE_LIGHT, chance);

        return light * (isAtTheSun ? clear : clear * passedOverTheAir(from, toward, far));
    }
};

static const uint AT_THE_SUN = 0;
static const uint AT_THE_SUN_AND_THE_LIGHTS = 2;

float3 onTheDiscOfTheMoon(float3 along, float3 moonlight)
{
    float3 aside = (along - frame.towardTheMoon * dot(along, frame.towardTheMoon)) / frame.sineOfTheMoon;
    float facing = sqrt(saturate(1.0 - dot(aside, aside)));
    float lit = dot(aside - frame.towardTheMoon * facing, frame.towardWhatLightsTheMoon);

    return lit > 0.0
        ? moonlight * (frame.moonOverItsDisc * 2.0 * lit / (lit + facing))
        : float3(0.0);
}

public bool isOnTheMoon(float3 along)
{
    return dot(along, frame.towardTheMoon) >= frame.cosineOfTheMoon;
}

public float3 sunToward(float3 from, float3 along)
{
    float3 light = 0.0;

    if (frame.moonShines == 0 && dot(along, frame.towardTheSun) >= frame.cosineOfTheSun)
    {
        light += sunlightAboveTheClouds(from) / frame.solidAngleOfTheSun;
    }

    if (isOnTheMoon(along))
    {
        light += onTheDiscOfTheMoon(along, frame.moonShines != 0 ? sunlightAboveTheClouds(from) : frame.moonlight);
    }

    return light;
}

public float densityOfASpotOn(float3 spanned, float3 along, float far)
{
    float area = length(spanned) * 0.5;
    float cosine = abs(dot(spanned, along)) / max(area * 2.0, 1e-20);

    return far * far / max(area * cosine, 1e-12);
}

Offered offeredByTheLamp(uint index, float2 two, Catching catching)
{
    float3 place = catching.place;
    Lamp lamp = lamps[index];
    Offered offered = Offered.nothing();
    float3 to = lamp.position - place;
    float squared = dot(to, to);

    if (squared <= lamp.radius * lamp.radius)
    {
        return offered;
    }

    float z = 1.0 - two.x * 2.0;
    float out = sqrt(saturate(1.0 - z * z));
    float3 aside = float3(out * cos(2.0 * PI * two.y), out * sin(2.0 * PI * two.y), z) * lamp.radius;

    aside *= signed(dot(aside, -to));
    to += aside;

    float far = length(to);

    offered.toward = to / far;
    offered.far = far;

    float aimed = saturate((dot(-offered.toward, lamp.toward) - lamp.cosineOfTheEdge) * lamp.sharpness);

    offered.light = lamp.candela * (aimed * aimed / max(squared, NEAREST_LIGHT));
    offered.densityOfASpot = 1.0;

    if (lamp.hasAPattern() && aimed > 0.0)
    {
        offered.light *= lamp.patternOn(catching);
    }

    return offered;
}

Offered offeredByTheTriangle(Instance instance, uint triangle, float2 two, float3 place)
{
    uint3 corners = cornersOf(instance, triangle);
    float3 a = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.x));
    float3 b = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.y));
    float3 c = placed(instance.worldFromGrid, gridPlace(instance.corners, corners.z));
    float root = sqrt(two.x);
    float3 weights = float3(1.0 - root, root * (1.0 - two.y), root * two.y);
    float3 to = a * weights.x + b * weights.y + c * weights.z - place;
    float squared = max(dot(to, to), NEAREST_LIGHT);
    float far = sqrt(squared);
    float2 at = textureAt(instance, corners.x) * weights.x
        + textureAt(instance, corners.y) * weights.y
        + textureAt(instance, corners.z) * weights.z;
    Offered offered;

    offered.toward = to / far;
    offered.far = far;
    offered.hasAnArea = true;
    offered.light = glowOf(
        materials[instance.material],
        Laying.onATriangle(instance, triangle, weights.yz, at, reachOf(0.0)));
    offered.densityOfASpot = densityOfASpotOn(cross(b - a, c - a), offered.toward, far);

    return offered;
}

public Offered offeredByWhatWasDrawn(Drawn drawn, float2 two, Catching catching)
{
    if (drawn.share <= 0.0)
    {
        return Offered.nothing();
    }

    return drawn.lamp == NO_LIGHT
        ? offeredByTheTriangle(instances[drawn.instance], drawn.triangle, two, catching.place)
        : offeredByTheLamp(drawn.lamp, two, catching);
}

public Offered offeredBy(Light light, float2 two, Catching catching)
{
    return (light.source & A_LAMP) != 0
        ? offeredByTheLamp(light.source & ~A_LAMP, two, catching)
        : offeredByTheTriangle(instances[light.source], light.triangle, two, catching.place);
}

public Drawn drawnInTurn(uint turn, uint turns, Stands stands, inout Chance chance)
{
    return drawnFor(stands, (float(turn) + chance.one()) / float(turns), chance.one());
}

public uint numberOf(Drawn drawn)
{
    if (drawn.share <= 0.0)
    {
        return NO_LIGHT;
    }

    return drawn.lamp == NO_LIGHT
        ? instances[drawn.instance].firstLight + drawn.triangle
        : frame.firstLamp + drawn.lamp;
}

public float heeded(float one, float other)
{
    return one / max(one + other, 1e-20);
}

public bool isSeldomFound(float byChance, float densityOfASpot)
{
    return byChance < densityOfASpot * SO_SELDOM_IT_IS_LEFT_TO_THE_LIGHTS;
}

public float heededAsALight(float share, float densityOfASpot, float byChance)
{
    return isSeldomFound(byChance, densityOfASpot)
        ? 1.0
        : heeded(share * densityOfASpot, byChance);
}

public float heededAsFound(float byChance, float densityOfASpot, Instance instance, uint triangle, Stands stands)
{
    return isSeldomFound(byChance, densityOfASpot)
        ? 0.0
        : heeded(byChance, shareOfTheTriangle(instance, triangle, stands) * densityOfASpot);
}

public struct Sunward
{
    public float3 light;
    public float3 toward;
    public bool mayBeReached;
};

float3 sunlightToward(float3 place, Lobes lobes, float3 toward)
{
    return sunlightAt(place)
        * heeded(1.0 / frame.solidAngleOfTheSun, densityOf(lobes, toward));
}

public float3 sunlightWithNothingInItsWay(float3 place, Lobes lobes)
{
    return sunlightToward(place, lobes, frame.towardTheSun) * scatteredBy(lobes, frame.towardTheSun);
}

public float3 somewhereInTheSun(inout Chance chance)
{
    float2 two = chance.two();
    float cosine = lerp(frame.cosineOfTheSun, 1.0, two.x);
    float sine = sqrt(max(1.0 - cosine * cosine, 0.0));
    float around = 2.0 * PI * two.y;

    return turnedTo(
        frame.towardTheSun,
        float3(sine * cos(around), sine * sin(around), cosine));
}

bool mayTheSunReach(Surface surface, Lobes lobes, float3 toward)
{
    return surface.mayBeLitFrom(toward) && densityOf(lobes, toward) > 0.0;
}

public Sunward sunwardOf(Surface surface, Lobes lobes, inout Chance chance)
{
    Sunward sunward;

    sunward.toward = somewhereInTheSun(chance);
    sunward.mayBeReached = mayTheSunReach(surface, lobes, sunward.toward);
    sunward.light = sunward.mayBeReached ? sunlightToward(surface.place, lobes, sunward.toward) : float3(0.0);

    return sunward;
}

public bool isSunlit(float3 place)
{
    return luminance(sunlightAt(place)) > 0.0;
}

struct Scatterer
{
    bool inTheFog;
    bool resamples;
    bool isLitByTheLightsAlone;
    bool isLitByTheSunAlone;
    Met met;
    float3 place;
    float3 along;
    float reach;
    float wide;
    Surface surface;
    Lobes lobes;

    static Scatterer onASurface(Surface surface, Lobes lobes, float wide)
    {
        Scatterer scatterer = {};

        scatterer.place = surface.place;
        scatterer.wide = wide;
        scatterer.surface = surface;
        scatterer.lobes = lobes;

        return scatterer;
    }

    static Scatterer inTheFogAt(Met met, float3 place, float3 along, float wide)
    {
        Scatterer scatterer = {};

        scatterer.inTheFog = true;
        scatterer.met = met;
        scatterer.place = place;
        scatterer.along = along;
        scatterer.wide = wide;

        return scatterer;
    }

    static Scatterer alongTheFog(Met met, float3 place, float3 along, float reach)
    {
        Scatterer scatterer = inTheFogAt(met, place, along, 0.0);

        scatterer.resamples = true;
        scatterer.reach = reach;

        return scatterer;
    }

    Stands standsAt(float3 at)
    {
        return inTheFog ? Stands.at(at, float3(0.0)) : surface.stands();
    }

    Catching catchingAt(float3 at)
    {
        return inTheFog
            ? Catching.inTheAir(at, resamples ? frame.angleOfAPixel * length(at) : wide)
            : Catching.onASpot(at, surface.facing, wide);
    }
};

Aimed atTheSunFrom(Scatterer scatterer, inout Chance chance)
{
    float3 sunlight = sunlightAt(scatterer.place);

    if (luminance(sunlight) <= 0.0)
    {
        return Aimed.atNothing();
    }

    float3 toward = somewhereInTheSun(chance);

    if (scatterer.inTheFog)
    {
        float turned = scatterer.met.phase(dot(scatterer.along, toward));

        return Aimed.atTheSun(
            sunlight * scatterer.met.colour() * (turned * scatterer.met.weight)
                * heeded(1.0 / frame.solidAngleOfTheSun, turned),
            scatterer.place,
            toward);
    }

    if (!mayTheSunReach(scatterer.surface, scatterer.lobes, toward))
    {
        return Aimed.atNothing();
    }

    return Aimed.atTheSun(
        sunlight * heeded(1.0 / frame.solidAngleOfTheSun, densityOf(scatterer.lobes, toward))
            * scatteredBy(scatterer.lobes, toward),
        scatterer.surface.leftToward(toward),
        toward);
}

Aimed atTheLights(Scatterer scatterer, uint candidates, inout Chance chance)
{
    Met met = scatterer.met;
    float3 at = scatterer.place;
    float3 chosen = 0.0;
    float chosenWeight = 0.0;
    float together = 0.0;
    float3 chosenAt = 0.0;
    float3 toward = 0.0;
    float far = 0.0;

    for (uint candidate = 0; candidate < candidates; candidate++)
    {
        if (scatterer.resamples)
        {
            met = metSomewhere(0.0, scatterer.along, scatterer.reach, chance);
            at = scatterer.along * met.far;
        }

        Drawn drawn = drawnInTurn(candidate, candidates, scatterer.standsAt(at), chance);
        Offered offered = offeredByWhatWasDrawn(drawn, chance.two(), scatterer.catchingAt(at));
        float density = drawn.share * offered.densityOfASpot;

        if (density <= 0.0)
        {
            continue;
        }

        float3 arriving = 0.0;
        float turned = 0.0;

        if (scatterer.inTheFog)
        {
            turned = met.phase(dot(scatterer.along, offered.toward));
            arriving = offered.light * met.colour() * (turned * met.weight);
        }
        else
        {
            if (!scatterer.surface.mayBeLitFrom(offered.toward))
            {
                continue;
            }

            arriving = offered.light * scatteredBy(scatterer.lobes, offered.toward);
        }

        if (offered.hasAnArea)
        {
            if (!scatterer.inTheFog)
            {
                turned = densityOf(scatterer.lobes, offered.toward);
            }

            arriving *= scatterer.isLitByTheLightsAlone
                ? 1.0
                : heededAsALight(drawn.share, offered.densityOfASpot, turned);
        }

        float wanted = luminance(arriving);
        float weight = wanted / density;

        together += weight;

        if (weight > 0.0 && chance.one() * together < weight)
        {
            chosen = arriving;
            chosenWeight = wanted;
            chosenAt = at;
            toward = offered.toward;
            far = offered.far;
        }
    }

    if (chosenWeight <= 0.0)
    {
        return Aimed.atNothing();
    }

    float3 light = chosen * (together / (float(candidates) * chosenWeight));

    return Aimed.atALight(
        light,
        scatterer.inTheFog ? chosenAt : scatterer.surface.leftToward(toward),
        toward,
        far);
}

struct Arrived
{
    float3 light;
    float far;
};

Arrived arrivedAt(Scatterer scatterer, uint candidates, float far, inout Chance chance)
{
    Arrived arrived;
    float brightest = 0.0;

    arrived.light = 0.0;
    arrived.far = far;

    [loop]
    for (uint turn = 0; turn < AT_THE_SUN_AND_THE_LIGHTS; turn++)
    {
        Aimed aimed = Aimed.atNothing();

        if (turn == AT_THE_SUN)
        {
            aimed = atTheSunFrom(scatterer, chance);
        }
        else if (frame.lights > 0 && !scatterer.isLitByTheSunAlone)
        {
            aimed = atTheLights(scatterer, candidates, chance);
        }

        float3 light = aimed.reached(chance);
        float bright = luminance(light);

        arrived.light += light;
        arrived.far = turn != AT_THE_SUN && bright > brightest ? length(aimed.from) : arrived.far;
        brightest = bright;
    }

    return arrived;
}

public float3 arrivingAt(Surface surface, Lobes lobes, uint candidates, inout Chance chance)
{
    return arrivedAt(Scatterer.onASurface(surface, lobes, AS_WIDE_AS_A_PIXEL), candidates, 0.0, chance).light;
}

public float3 arrivingByTheLightsAlone(
    Surface surface,
    Lobes lobes,
    float wide,
    uint candidates,
    inout Chance chance)
{
    Scatterer scatterer = Scatterer.onASurface(surface, lobes, wide);

    scatterer.isLitByTheLightsAlone = frame.isSeenStraightOn == 0;

    return arrivedAt(scatterer, candidates, 0.0, chance).light;
}

public float3 arrivingInTheFog(
    Met met,
    float3 place,
    float3 along,
    float wide,
    uint candidates,
    inout Chance chance)
{
    Scatterer scatterer = Scatterer.inTheFogAt(met, place, along, wide);

    scatterer.isLitByTheSunAlone = met.isOfTheWhole();

    return arrivedAt(scatterer, candidates, met.far, chance).light;
}

float3 arrivingWhereItIsMet(
    Met met,
    Drawn drawn,
    float2 spot,
    float3 from,
    float3 along,
    float wide,
    inout Chance chance)
{
    float3 place = from + along * met.far;
    Offered offered = offeredByWhatWasDrawn(drawn, spot, Catching.inTheAir(place, wide));
    float density = drawn.share * offered.densityOfASpot;

    if (density <= 0.0 || luminance(offered.light) <= 0.0)
    {
        return 0.0;
    }

    float3 light = offered.light * met.colour() * (met.phase(dot(along, offered.toward)) * met.weight / density);

    return Aimed.atALight(light, place, offered.toward, offered.far).reached(chance);
}

public float3 arrivingAlongTheFogByALight(
    float3 from,
    float3 along,
    float far,
    float spread,
    inout Chance chance)
{
    if (frame.lights == 0 || frame.fogThickness <= 0.0)
    {
        return 0.0;
    }

    Drawn drawn = drawnWhicheverWayItFaces(from, chance.one(), chance.one());
    float2 spot = chance.two();
    Offered seen = offeredByWhatWasDrawn(drawn, spot, Catching.inTheAir(from, 0.0));
    Met met = metAbout(from + seen.toward * seen.far, from, along, far, chance.one());

    return arrivingWhereItIsMet(met, drawn, spot, from, along, spread * met.far, chance);
}

bool shinesAsALamp(Drawn drawn)
{
    return drawn.share > 0.0
        && (drawn.lamp != NO_LIGHT || (instances[drawn.instance].slotAmongTheBoughs & SHINES_AS_A_LAMP) != 0);
}

float3 arrivingAlongTheWholeFogByALamp(float3 from, float3 along, float far, float width, inout Chance chance)
{
    Drawn drawn = drawnWhicheverWayItFaces(from, chance.one(), chance.one());

    if (!shinesAsALamp(drawn))
    {
        return 0.0;
    }

    float2 spot = chance.two();
    Offered seen = offeredByWhatWasDrawn(drawn, spot, Catching.inTheAir(from, 0.0));
    Met met = metAbout(from + seen.toward * seen.far, from, along, far, chance.one());

    return arrivingWhereItIsMet(met, drawn, spot, from, along, width + frame.angleOfAPixel * met.far, chance);
}

float3 arrivingAlongTheMurksByALamp(float3 from, float3 along, float far, float width, inout Chance chance)
{
    Met met = metSomewhere(from, along, far, chance);

    if (met.share <= 0.0 || met.isOfTheWhole())
    {
        return 0.0;
    }

    Drawn drawn = drawnFor(Stands.at(from + along * met.far, float3(0.0)), chance.one(), chance.one());

    if (!shinesAsALamp(drawn))
    {
        return 0.0;
    }

    return met.share
        * arrivingWhereItIsMet(met, drawn, chance.two(), from, along, width + frame.angleOfAPixel * met.far, chance);
}

public float3 arrivingAlongTheFogByALamp(float3 from, float3 along, float far, float width, inout Chance chance)
{
    float3 arriving = 0.0;

    if (frame.lights == 0)
    {
        return arriving;
    }

    if (frame.fogThickness > 0.0)
    {
        arriving += arrivingAlongTheWholeFogByALamp(from, along, far, width, chance);
    }

    if (frame.murks > 0)
    {
        arriving += arrivingAlongTheMurksByALamp(from, along, far, width, chance);
    }

    return arriving;
}

public struct Ray
{
    public float3 from;
    public float3 along;
    public float width;
    public float spread;
    public float density;
    public Stands scatteredAt;
    public bool straight;
    public float behind;
    public bool inside;
    public float3 absorbed;
    public uint water;

    [mutating]
    public void goesOnFrom(uint instance, Surface surface, Scattered next, float far)
    {
        from = next.passesThrough ? surface.leftFrom(true) : surface.leftToward(next.toward);
        along = next.toward;
        spread += next.spread;

        if (next.passesThrough || surface.within)
        {
            behind += far;
        }
        else
        {
            behind = 0.0;
            density = next.density;
            scatteredAt = surface.stands();
            straight = false;
        }

        if (surface.solid)
        {
            inside = next.passesThrough != surface.within;
            absorbed = inside ? surface.absorbed : float3(0.0);
            water = inside && surface.waved ? instance : NO_WATER;
        }
    }
};

public struct Along
{
    public float3 light;
    public float far;
    public float3 facing;
};

public Ray leaving(uint instance, Surface surface, Scattered next, float far)
{
    Ray ray;

    ray.spread = frame.angleOfAPixel;
    ray.width = frame.angleOfAPixel * far;
    ray.density = 1.0;
    ray.scatteredAt = surface.stands();
    ray.straight = true;
    ray.behind = 0.0;
    ray.inside = false;
    ray.absorbed = 0.0;
    ray.water = NO_WATER;

    ray.goesOnFrom(instance, surface, next, far);

    return ray;
}

static const uint CANDIDATES_OF_THE_FOG = 2;
static const float SPREAD_BY_FOG = 0.2;
static const float NARROWER_THAN_A_HELD_CLOUD = 0.05;

Ray scatteredByFog(Met met, float3 place, float3 along, float width, float spread, inout Chance chance)
{
    Ray ray;

    ray.from = place;
    ray.along = met.turned(along, chance);
    ray.width = width;
    ray.spread = spread + SPREAD_BY_FOG;
    ray.density = met.phase(dot(along, ray.along));
    ray.scatteredAt = Stands.at(place, float3(0.0));
    ray.straight = false;
    ray.behind = 0.0;
    ray.inside = false;
    ray.absorbed = 0.0;
    ray.water = NO_WATER;

    return ray;
}

bool mayGoOn(uint bounce, inout float3 through, inout Chance chance)
{
    if (bounce >= BOUNCES_BEFORE_A_PATH_MAY_END)
    {
        float lasting = clamp(max(through.r, max(through.g, through.b)), 0.05, 1.0);

        if (chance.one() >= lasting)
        {
            return false;
        }

        through /= lasting;
    }

    return any(through > 0.0);
}

struct Opening
{
    bool isOpen;
    bool goesOn;
    float3 along;
    float far;
    Met met;
    float3 straight;
    float seenAt;
};

public Along gatheredAlong<let LIGHT_SEEPS : bool>(Ray first, uint bounces, inout Chance chance)
{
    Opening opening = {};

    return gathered<true, LIGHT_SEEPS>(opening, first, bounces, chance);
}

Along gathered<let SHOWS_DECALS : bool, let LIGHT_SEEPS : bool>(
    inout Opening opening,
    Ray first,
    uint bounces,
    inout Chance chance)
{
    Ray ray = first;
    Along found;
    float3 through = 1.0;

    found.light = 0.0;
    found.far = WITHOUT_END;
    found.facing = -ray.along;

    bool onlyThrough = ray.straight;
    uint bounce = 0;
    uint passed = 0;
    uint opens = opening.isOpen ? 1 : 0;

    for (uint turn = 0; turn <= bounces + MOST_PASSED_FREELY + opens; turn++)
    {
        bool isOpening = turn < opens;
        uint step = turn - min(turn, opens);
        Struck hit = {};
        bool isSpent = bounce == bounces;
        bool isInTheFog = false;
        float3 place = 0.0;
        Met met = {};
        Surface surface = {};
        Lobes lobes = {};

        if (isOpening)
        {
            met = metSomewhere(0.0, opening.along, opening.far, chance);
            opening.met = met;
            opening.seenAt = met.far;

            if (met.share <= 0.0)
            {
                return found;
            }

            place = opening.along * met.far;
            isInTheFog = true;
        }
        else
        {
            hit = struckWithin(ray.water, ray.from, ray.along, chance);

            if (ray.inside)
            {
                through *= exp(-ray.absorbed * (hit.anything ? hit.far : WITHOUT_END));
            }
            else if (thereIsFog())
            {
                float reach = hit.anything ? hit.far : metresOfNothing(ray.from, ray.along);

                if (isMetFirst(ray.from, ray.along, reach, chance, met))
                {
                    place = ray.from + ray.along * met.far;
                    isInTheFog = true;

                    if (step == 0)
                    {
                        found.far = met.far;
                    }
                    else if (onlyThrough)
                    {
                        found.far += met.far;
                    }

                    onlyThrough = false;

                    Hazed air = hazedAlong(ray.from, ray.along, met.far);

                    found.light += through * air.light;
                    through *= air.passed;

                    if (isSpent)
                    {
                        break;
                    }
                }
            }
        }

        float width = 0.0;
        Bared bared;

        if (!isInTheFog)
        {
            if (!hit.anything)
            {
                float3 sun = sunToward(ray.from, ray.along);

                if (!ray.straight)
                {
                    sun *= heeded(ray.density, 1.0 / frame.solidAngleOfTheSun);
                }

                float3 sky = skyFromAt(ray.from, ray.along, ray.spread) + sun;

                found.light += through * (frame.clouds.there != 0
                    ? skyThroughTheClouds(
                        ray.from,
                        ray.along,
                        sky,
                        ray.spread < NARROWER_THAN_A_HELD_CLOUD,
                        chance.one())
                    : sky);

                return found;
            }

            Instance instance = instances[hit.instance];
            Material material = tinted(
                materials[instance.material],
                instance,
                hit.triangle,
                hit.between);

            Triangle triangle = triangleOf(instance, hit.triangle);
            Reached reached = reachedIn(instance, triangle, hit.between);

            width = ray.width + ray.spread * hit.far;

            Laying laying = layingAlong(instance, hit, reached, width, ray.along);

            surface = surfaceOf(instance, reached, material, laying, -ray.along, bared);
            remembersWhatARayMet(instance.material, laying, step);

            if (step == 0)
            {
                found.far = hit.far;
                found.facing = surface.facing;
            }
            else if (onlyThrough)
            {
                found.far += hit.far;
            }

            if (!ray.inside)
            {
                Hazed air = hazedAlong(ray.from, ray.along, hit.far);

                found.light += through * air.light;
                through *= air.passed;
            }

            if (any(surface.glow > 0.0))
            {
                float weight = 1.0;

                if (!ray.straight && instance.firstLight != NO_LIGHT)
                {
                    float3 spanned = cross(
                        placed(instance.worldFromGrid, triangle.corners[1].position)
                            - placed(instance.worldFromGrid, triangle.corners[0].position),
                        placed(instance.worldFromGrid, triangle.corners[2].position)
                            - placed(instance.worldFromGrid, triangle.corners[0].position));

                    weight = heededAsFound(
                        ray.density,
                        densityOfASpotOn(spanned, ray.along, ray.behind + hit.far),
                        instance,
                        hit.triangle,
                        ray.scatteredAt);
                }

                found.light += through * surface.glow * weight;
            }

            if (isSpent && (surface.transmission <= 0.0 || passed == MOST_PASSED_FREELY))
            {
                break;
            }

            if (SHOWS_DECALS)
            {
                wearsItsDecals(
                    surface,
                    bared,
                    hit.instance,
                    Footprint.ofARay(width / max(abs(dot(surface.facing, ray.along)), 0.1)),
                    -ray.along);
                wearsTheWeather(
                    surface,
                    bared,
                    hit.instance,
                    width / max(abs(dot(surface.facing, ray.along)), 0.1),
                    -ray.along);
            }

            if (LIGHT_SEEPS && anySeeps())
            {
                surface.partsWithWhatSeeps(width);
            }

            lobes = lobesOf(surface, -ray.along);

            if (LIGHT_SEEPS && anySeeps())
            {
                through *= maySeep(hit.instance, surface, lobes, width, chance);
            }
        }

        if (isOpening || !isSpent)
        {
            Scatterer scatterer = {};
            uint candidates = max(frame.candidates / 4, 1);

            if (isOpening)
            {
                scatterer = Scatterer.alongTheFog(met, place, opening.along, opening.far);
                candidates = frame.candidates * CANDIDATES_OF_THE_FOG;
            }
            else if (isInTheFog)
            {
                scatterer = Scatterer.inTheFogAt(met, place, ray.along, ray.width + ray.spread * met.far);
            }
            else
            {
                scatterer = Scatterer.onASurface(
                    surface,
                    lobes,
                    width / max(abs(dot(surface.facing, ray.along)), 0.1));
            }

            Arrived arrived = arrivedAt(scatterer, candidates, met.far, chance);

            if (isOpening)
            {
                opening.straight = arrived.light;
                opening.seenAt = arrived.far;

                if (!opening.goesOn)
                {
                    return found;
                }

                ray = scatteredByFog(
                    met,
                    place,
                    opening.along,
                    frame.angleOfAPixel * met.far,
                    frame.angleOfAPixel,
                    chance);
                onlyThrough = ray.straight;

                continue;
            }

            found.light += through * arrived.light;
        }

        if (isInTheFog)
        {
            through *= met.colour();

            if (!mayGoOn(bounce, through, chance))
            {
                break;
            }

            ray = scatteredByFog(
                met,
                place,
                ray.along,
                ray.width + ray.spread * met.far,
                ray.spread,
                chance);
            bounce++;

            continue;
        }

        Scattered next = scattered(surface, lobes, chance);
        bool isFree = passed < MOST_PASSED_FREELY && (next.passesThrough || surface.within);

        if (isSpent && !isFree)
        {
            break;
        }

        through *= next.weight;
        passed += isFree ? 1 : 0;
        bounce += isFree ? 0 : 1;

        if (!mayGoOn(step, through, chance))
        {
            break;
        }

        ray.width = width;
        ray.goesOnFrom(hit.instance, surface, next, hit.far);
        onlyThrough = onlyThrough && next.passesThrough;
    }

    return found;
}

public struct Glimpsed
{
    public float share;
    public float far;
    public float3 straight;
    public float3 around;
};

public Glimpsed scatteredTowardTheEye<let LIGHT_SEEPS : bool>(float3 along, float far, uint bounces, inout Chance chance)
{
    Opening opening = {};
    Ray first = {};
    Glimpsed found;

    opening.isOpen = true;
    opening.goesOn = bounces > 0;
    opening.along = along;
    opening.far = far;

    Along gatheredAfter = gathered<false, LIGHT_SEEPS>(opening, first, bounces > 0 ? bounces - 1 : 0, chance);

    found.share = opening.met.share;
    found.far = opening.met.share > 0.0 ? opening.seenAt : opening.met.far;
    found.straight = opening.met.share > 0.0 ? opening.straight : 0.0;
    found.around = 0.0;

    if (opening.met.share > 0.0 && bounces > 0)
    {
        found.around = opening.met.colour() * (opening.met.weight * gatheredAfter.light);
    }

    return found;
}
