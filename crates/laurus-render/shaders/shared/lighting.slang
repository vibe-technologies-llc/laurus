module lighting;

import generated.colour;
import shared.drawing;
import shared.dome;
import shared.chance;
import shared.fog;
import shared.haze;
import shared.overcast;
import shared.viewed;
import shared.scattering;
import shared.shape;
import shared.world;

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

public struct Lamp
{
    public float3 position;
    public float radius;
    public float3 candela;
    public float cosineOfTheEdge;
    public float3 toward;
    public float sharpness;
};

[[vk::binding(5, 0)]] public RaytracingAccelerationStructure traced;
[[vk::binding(6, 0)]] public StructuredBuffer<Light> lights;
[[vk::binding(7, 0)]] public StructuredBuffer<Lamp> lamps;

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

Reach reachOf(float level)
{
    Reach reach;

    reach.over = 0.0;
    reach.under = 0.0;
    reach.level = max(level, 0.0);

    return reach;
}

Laying layingAlong(Instance instance, Struck hit, Reached reached, float width, float3 along)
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

bool isPassedBy(uint instance, uint triangle, float2 between, float width, float chance)
{
    Instance held = instances[instance];
    Material material = materials[held.material];

    if ((material.flags & (CUT_BELOW | CUT_BY_CHANCE)) == 0)
    {
        return false;
    }

    uint3 corners = cornersOf(held, triangle);
    float2 at = textureAt(held.corners, corners.x) * (1.0 - between.x - between.y)
        + textureAt(held.corners, corners.y) * between.x
        + textureAt(held.corners, corners.z) * between.y;

    material = tinted(material, held, triangle, between);

    return isCutAway(material, at, reachOf(width), chance);
}

public Struck struck(float3 from, float3 along, float width, inout Chance chance)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Struck result;

    ray.Origin = from;
    ray.Direction = along;
    ray.TMin = 0.0;
    ray.TMax = WITHOUT_END;

    query.TraceRayInline(traced, RAY_FLAG_NONE, NOT_CUT, ray);

    while (query.Proceed())
    {
        if (query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE
            && !isPassedBy(
                query.CandidateInstanceID(),
                query.CandidatePrimitiveIndex(),
                query.CandidateTriangleBarycentrics(),
                0.0,
                chance.one()))
        {
            query.CommitNonOpaqueTriangleHit();
        }
    }

    result.anything = query.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
    result.instance = query.CommittedInstanceID();
    result.triangle = query.CommittedPrimitiveIndex();
    result.between = query.CommittedTriangleBarycentrics();
    result.far = query.CommittedRayT();

    return result;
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

    float3 over(float far)
    {
        return passed * exp(-max(taken + max(open, 0.0) * far, 0.0));
    }
};

public float3 reachingThroughNothing(float3 from, float3 along, float far, inout Chance chance)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    Dimmed dimmed = Dimmed.notAtAll();

    ray.Origin = from;
    ray.Direction = along;
    ray.TMin = 0.0;
    ray.TMax = far;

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
            dimmed.crosses(
                tinted(
                    material,
                    instances[instance],
                    query.CandidatePrimitiveIndex(),
                    query.CandidateTriangleBarycentrics()),
                query.CandidateTriangleFrontFace(),
                query.CandidateTriangleRayT());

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
        : dimmed.over(far);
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

float densityOfASpotOn(float3 spanned, float3 along, float far)
{
    float area = length(spanned) * 0.5;
    float cosine = abs(dot(spanned, along)) / max(area * 2.0, 1e-20);

    return far * far / max(area * cosine, 1e-12);
}

Offered offeredByTheLamp(uint index, float2 two, float3 place)
{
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
    float2 at = textureAt(instance.corners, corners.x) * weights.x
        + textureAt(instance.corners, corners.y) * weights.y
        + textureAt(instance.corners, corners.z) * weights.z;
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

public Offered offeredByWhatWasDrawn(Drawn drawn, float2 two, float3 place)
{
    if (drawn.share <= 0.0)
    {
        return Offered.nothing();
    }

    return drawn.lamp == NO_LIGHT
        ? offeredByTheTriangle(instances[drawn.instance], drawn.triangle, two, place)
        : offeredByTheLamp(drawn.lamp, two, place);
}

public Offered offeredBy(Light light, float2 two, float3 place)
{
    return (light.source & A_LAMP) != 0
        ? offeredByTheLamp(light.source & ~A_LAMP, two, place)
        : offeredByTheTriangle(instances[light.source], light.triangle, two, place);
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

float heededAsFound(float byChance, float densityOfASpot, Instance instance, uint triangle, Stands stands)
{
    return isSeldomFound(byChance, densityOfASpot)
        ? 0.0
        : heeded(byChance, shareOfTheTriangle(instance, triangle, stands) * densityOfASpot);
}

Aimed atTheLights(Surface surface, Lobes lobes, uint candidates, inout Chance chance)
{
    float3 chosen = 0.0;
    float chosenWeight = 0.0;
    float together = 0.0;
    float3 toward = 0.0;
    float far = 0.0;
    Stands stands = surface.stands();

    for (uint candidate = 0; candidate < candidates; candidate++)
    {
        Drawn drawn = drawnInTurn(candidate, candidates, stands, chance);
        Offered offered = offeredByWhatWasDrawn(drawn, chance.two(), surface.place);
        float density = drawn.share * offered.densityOfASpot;

        if (density <= 0.0 || !surface.mayBeLitFrom(offered.toward))
        {
            continue;
        }

        float3 arriving = offered.light * scatteredBy(lobes, offered.toward);

        if (offered.hasAnArea)
        {
            arriving *= heededAsALight(
                drawn.share,
                offered.densityOfASpot,
                densityOf(lobes, offered.toward));
        }

        float wanted = luminance(arriving);
        float weight = wanted / density;

        together += weight;

        if (weight > 0.0 && chance.one() * together < weight)
        {
            chosen = arriving;
            chosenWeight = wanted;
            toward = offered.toward;
            far = offered.far;
        }
    }

    if (chosenWeight <= 0.0)
    {
        return Aimed.atNothing();
    }

    float3 light = chosen * (together / (float(candidates) * chosenWeight));

    return Aimed.atALight(light, surface.leftToward(toward), toward, far);
}

public struct Sunlit
{
    public float3 light;
    public float3 toward;
    public float3 reached;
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

float3 somewhereInTheSun(inout Chance chance)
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

public Sunlit sunlightOn(Surface surface, Lobes lobes, inout Chance chance)
{
    Sunlit sunlit;

    sunlit.toward = somewhereInTheSun(chance);
    sunlit.light = 0.0;
    sunlit.reached = 0.0;

    if (!mayTheSunReach(surface, lobes, sunlit.toward))
    {
        return sunlit;
    }

    sunlit.reached = reaching(surface.leftToward(sunlit.toward), sunlit.toward, WITHOUT_END, chance);
    sunlit.light = sunlightToward(surface.place, lobes, sunlit.toward) * sunlit.reached;

    return sunlit;
}

public bool isSunlit(float3 place)
{
    return luminance(sunlightAt(place)) > 0.0;
}

Aimed atTheSun(Surface surface, Lobes lobes, inout Chance chance)
{
    float3 toward = somewhereInTheSun(chance);

    if (!mayTheSunReach(surface, lobes, toward))
    {
        return Aimed.atNothing();
    }

    return Aimed.atTheSun(
        sunlightToward(surface.place, lobes, toward) * scatteredBy(lobes, toward),
        surface.leftToward(toward),
        toward);
}

public float3 arrivingAt(Surface surface, Lobes lobes, uint candidates, inout Chance chance)
{
    float3 light = 0.0;

    [loop]
    for (uint turn = 0; turn < AT_THE_SUN_AND_THE_LIGHTS; turn++)
    {
        Aimed aimed = Aimed.atNothing();

        if (turn == AT_THE_SUN)
        {
            if (isSunlit(surface.place))
            {
                aimed = atTheSun(surface, lobes, chance);
            }
        }
        else if (frame.lights > 0)
        {
            aimed = atTheLights(surface, lobes, candidates, chance);
        }

        light += aimed.reached(chance);
    }

    return light;
}

struct InTheFog
{
    float3 light;
    float strength;
    float together;
    float3 place;
    float3 toward;
    float far;

    static InTheFog nothing()
    {
        InTheFog found;

        found.light = 0.0;
        found.strength = 0.0;
        found.together = 0.0;
        found.place = 0.0;
        found.toward = 0.0;
        found.far = 0.0;

        return found;
    }

    [mutating]
    void considers(uint turn, uint turns, Met met, float3 at, float3 along, inout Chance chance)
    {
        Drawn drawn = drawnInTurn(turn, turns, Stands.at(at, float3(0.0)), chance);
        Offered offered = offeredByWhatWasDrawn(drawn, chance.two(), at);
        float density = drawn.share * offered.densityOfASpot;

        if (density <= 0.0)
        {
            return;
        }

        float turned = met.phase(dot(along, offered.toward));
        float3 arriving = offered.light * met.colour() * (turned * met.weight);

        if (offered.hasAnArea)
        {
            arriving *= heededAsALight(drawn.share, offered.densityOfASpot, turned);
        }

        float wanted = luminance(arriving);
        float weight = wanted / density;

        together += weight;

        if (weight > 0.0 && chance.one() * together < weight)
        {
            light = arriving;
            strength = wanted;
            place = at;
            toward = offered.toward;
            far = offered.far;
        }
    }

    Aimed chosenOf(uint candidates)
    {
        return strength > 0.0
            ? Aimed.atALight(light * (together / (float(candidates) * strength)), place, toward, far)
            : Aimed.atNothing();
    }
};

Aimed atTheSunFromTheFog(Met met, float3 place, float3 along, inout Chance chance)
{
    if (!isSunlit(place))
    {
        return Aimed.atNothing();
    }

    float3 toward = somewhereInTheSun(chance);
    float turned = met.phase(dot(along, toward));

    return Aimed.atTheSun(
        sunlightAt(place) * met.colour() * (turned * met.weight)
            * heeded(1.0 / frame.solidAngleOfTheSun, turned),
        place,
        toward);
}

Aimed atTheLightsFromTheFog(Met met, float3 place, float3 along, uint candidates, inout Chance chance)
{
    InTheFog found = InTheFog.nothing();

    for (uint candidate = 0; candidate < candidates; candidate++)
    {
        found.considers(candidate, candidates, met, place, along, chance);
    }

    return found.chosenOf(candidates);
}

float3 arrivingInTheFog(Met met, float3 place, float3 along, uint candidates, inout Chance chance)
{
    float3 light = 0.0;

    [loop]
    for (uint turn = 0; turn < AT_THE_SUN_AND_THE_LIGHTS; turn++)
    {
        Aimed aimed = Aimed.atNothing();

        if (turn == AT_THE_SUN)
        {
            aimed = atTheSunFromTheFog(met, place, along, chance);
        }
        else if (frame.lights > 0)
        {
            aimed = atTheLightsFromTheFog(met, place, along, candidates, chance);
        }

        light += aimed.reached(chance);
    }

    return light;
}

Aimed atTheLightsAlongTheFog(float3 along, float far, uint candidates, inout Chance chance)
{
    InTheFog found = InTheFog.nothing();

    for (uint candidate = 0; candidate < candidates; candidate++)
    {
        Met met = metSomewhere(0.0, along, far, chance);

        found.considers(candidate, candidates, met, along * met.far, along, chance);
    }

    return found.chosenOf(candidates);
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

    [mutating]
    public void goesOnFrom(Surface surface, Scattered next, float far)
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
        }
    }
};

public struct Along
{
    public float3 light;
    public float far;
    public float3 facing;
};

public Ray leaving(Surface surface, Scattered next, float far)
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

    ray.goesOnFrom(surface, next, far);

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

public Along gatheredAlong(Ray first, uint bounces, inout Chance chance)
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

    for (uint step = 0; step <= bounces + MOST_PASSED_FREELY; step++)
    {
        Struck hit = struck(ray.from, ray.along, ray.width, chance);

        if (ray.inside)
        {
            through *= exp(-ray.absorbed * (hit.anything ? hit.far : WITHOUT_END));
        }
        else if (thereIsFog())
        {
            float reach = hit.anything ? hit.far : metresOfNothing(ray.from, ray.along);
            Met met;

            if (isMetFirst(ray.from, ray.along, reach, chance, met))
            {
                float3 place = ray.from + ray.along * met.far;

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

                if (bounce == bounces)
                {
                    break;
                }

                found.light += through
                    * arrivingInTheFog(met, place, ray.along, max(frame.candidates / 4, 1), chance);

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
        }

        if (!hit.anything)
        {
            float3 sun = sunToward(ray.from, ray.along);

            if (!ray.straight)
            {
                sun *= heeded(ray.density, 1.0 / frame.solidAngleOfTheSun);
            }

            float3 sky = skyFromAt(ray.from, ray.along) + sun;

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
        float width = ray.width + ray.spread * hit.far;
        Surface surface = surfaceOf(
            instance,
            reached,
            material,
            layingAlong(instance, hit, reached, width, ray.along),
            -ray.along);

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

        bool isSpent = bounce == bounces;

        if (isSpent && (surface.transmission <= 0.0 || passed == MOST_PASSED_FREELY))
        {
            break;
        }

        Lobes lobes = lobesOf(surface, -ray.along);

        if (!isSpent)
        {
            found.light += through * arrivingAt(surface, lobes, max(frame.candidates / 4, 1), chance);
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
        ray.goesOnFrom(surface, next, hit.far);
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

public Glimpsed scatteredTowardTheEye(float3 along, float far, uint bounces, inout Chance chance)
{
    Met met = metSomewhere(0.0, along, far, chance);
    Glimpsed found;

    found.share = met.share;
    found.far = met.far;
    found.straight = 0.0;
    found.around = 0.0;

    if (met.share <= 0.0)
    {
        return found;
    }

    float3 place = along * met.far;

    float brightest = 0.0;

    [loop]
    for (uint turn = 0; turn < AT_THE_SUN_AND_THE_LIGHTS; turn++)
    {
        Aimed aimed = Aimed.atNothing();

        if (turn == AT_THE_SUN)
        {
            aimed = atTheSunFromTheFog(met, place, along, chance);
        }
        else if (frame.lights > 0)
        {
            aimed = atTheLightsAlongTheFog(along, far, frame.candidates * CANDIDATES_OF_THE_FOG, chance);
        }

        float3 light = aimed.reached(chance);
        float bright = luminance(light);

        found.straight += light;
        found.far = turn != AT_THE_SUN && bright > brightest ? length(aimed.from) : found.far;
        brightest = bright;
    }

    if (bounces > 0)
    {
        Ray ray = scatteredByFog(
            met,
            place,
            along,
            frame.angleOfAPixel * met.far,
            frame.angleOfAPixel,
            chance);

        found.around = met.colour() * (met.weight * gatheredAlong(ray, bounces - 1, chance).light);
    }

    return found;
}
