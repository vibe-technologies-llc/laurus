module lighting;

import generated.colour;
import shared.dome;
import shared.chance;
import shared.viewed;
import shared.scattering;
import shared.shape;
import shared.world;

static const uint BOUNCES_BEFORE_A_PATH_MAY_END = 1;
static const float FARTHEST = 1e6;
public static const float SHORT_OF_THE_LIGHT = 0.999;
static const float NEAREST_LIGHT = 1e-4;
public static const uint NOT_CUT = 0xff;

public struct Light
{
    public uint source;
    public uint triangle;
    public float share;
    public float chance;
    public uint otherwise;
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
[[vk::binding(8, 0)]] public Texture2D<float4> sky;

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
    public float density;
    public bool hasAnArea;
};

Reach reachOf(float level)
{
    Reach reach;

    reach.over = 0.0;
    reach.under = 0.0;
    reach.level = max(level, 0.0);

    return reach;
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
    ray.TMax = FARTHEST;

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

public float3 reaching(float3 from, float3 along, float far, inout Chance chance)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray;
    float3 through = 1.0;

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
            through *= material.transmission * saturate(material.colour.rgb);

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

    return query.CommittedStatus() == COMMITTED_TRIANGLE_HIT ? float3(0.0) : through;
}

public float3 skyToward(float3 along)
{
    uint width;
    uint height;

    sky.GetDimensions(width, height);

    float2 at = skyAt(along, frame.towardTheSun);

    at.y = clamp(at.y, 0.5 / float(height), 1.0 - 0.5 / float(height));

    return sky.SampleLevel(repeated, at, 0.0).rgb;
}

public float3 sunToward(float3 along)
{
    return dot(along, frame.towardTheSun) >= frame.cosineOfTheSun
        ? frame.sunlight / frame.solidAngleOfTheSun
        : float3(0.0);
}

public float densityOfTheTriangle(uint light, float3 spanned, float3 along, float far)
{
    float area = length(spanned) * 0.5;
    float cosine = abs(dot(spanned, along)) / max(area * 2.0, 1e-20);

    return lights[light].share * far * far / max(area * cosine, 1e-12);
}

public Offered offeredBy(uint index, float2 two, float3 place)
{
    Light light = lights[index];
    Offered offered;

    offered.light = 0.0;
    offered.density = 0.0;
    offered.toward = float3(0.0, 1.0, 0.0);
    offered.far = 0.0;
    offered.hasAnArea = false;

    if ((light.source & A_LAMP) != 0)
    {
        Lamp lamp = lamps[light.source & ~A_LAMP];
        float3 aside = float3(0.0);
        float3 to = lamp.position - place;
        float squared = dot(to, to);

        if (squared <= lamp.radius * lamp.radius)
        {
            return offered;
        }

        float z = 1.0 - two.x * 2.0;
        float out = sqrt(saturate(1.0 - z * z));

        aside = float3(out * cos(2.0 * PI * two.y), out * sin(2.0 * PI * two.y), z) * lamp.radius;
        aside *= signed(dot(aside, -to));
        to += aside;

        float far = length(to);

        offered.toward = to / far;
        offered.far = far;

        float aimed = saturate((dot(-offered.toward, lamp.toward) - lamp.cosineOfTheEdge) * lamp.sharpness);

        offered.light = lamp.candela * (aimed * aimed / max(squared, NEAREST_LIGHT));
        offered.density = light.share;

        return offered;
    }

    Instance instance = instances[light.source];
    uint3 corners = cornersOf(instance, light.triangle);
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

    offered.toward = to / far;
    offered.far = far;
    offered.hasAnArea = true;
    offered.light = glowOf(materials[instance.material], at, reachOf(0.0));
    offered.density = densityOfTheTriangle(index, cross(b - a, c - a), offered.toward, far);

    return offered;
}

public uint picked(inout Chance chance)
{
    float at = chance.one() * float(frame.lights);
    uint index = min(uint(at), frame.lights - 1);
    Light light = lights[index];

    return chance.one() < light.chance ? index : light.otherwise;
}

public float heeded(float one, float other)
{
    return one / max(one + other, 1e-20);
}

float3 fromTheLights(Surface surface, Lobes lobes, uint candidates, inout Chance chance)
{
    float3 chosen = 0.0;
    float chosenWeight = 0.0;
    float together = 0.0;
    float3 toward = 0.0;
    float far = 0.0;

    for (uint candidate = 0; candidate < candidates; candidate++)
    {
        Offered offered = offeredBy(picked(chance), chance.two(), surface.place);

        if (offered.density <= 0.0 || !surface.mayReach(offered.toward))
        {
            continue;
        }

        float3 arriving = offered.light * scatteredBy(lobes, offered.toward);

        if (offered.hasAnArea)
        {
            arriving *= heeded(offered.density, densityOf(lobes, offered.toward));
        }

        float wanted = luminance(arriving);
        float weight = wanted / offered.density;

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
        return 0.0;
    }

    float3 light = chosen * (together / (float(candidates) * chosenWeight));

    return light * reaching(
        surface.leftFrom(false),
        toward,
        far * SHORT_OF_THE_LIGHT,
        chance);
}

public struct Sunlit
{
    public float3 light;
    public float3 toward;
    public float3 reached;
};

float3 sunlightToward(Lobes lobes, float3 toward)
{
    return frame.sunlight
        * heeded(1.0 / frame.solidAngleOfTheSun, densityOf(lobes, toward));
}

public float3 sunlightWithNothingInItsWay(Lobes lobes)
{
    return sunlightToward(lobes, frame.towardTheSun) * scatteredBy(lobes, frame.towardTheSun);
}

public Sunlit sunlightOn(Surface surface, Lobes lobes, inout Chance chance)
{
    float2 two = chance.two();
    float cosine = lerp(frame.cosineOfTheSun, 1.0, two.x);
    float sine = sqrt(max(1.0 - cosine * cosine, 0.0));
    float around = 2.0 * PI * two.y;
    Sunlit sunlit;

    sunlit.toward = turnedTo(
        frame.towardTheSun,
        float3(sine * cos(around), sine * sin(around), cosine));
    sunlit.light = 0.0;
    sunlit.reached = 0.0;

    if (!surface.mayReach(sunlit.toward) || densityOf(lobes, sunlit.toward) <= 0.0)
    {
        return sunlit;
    }

    sunlit.reached = reaching(surface.leftFrom(false), sunlit.toward, FARTHEST, chance);
    sunlit.light = sunlightToward(lobes, sunlit.toward) * sunlit.reached;

    return sunlit;
}

float3 fromTheSun(Surface surface, Lobes lobes, inout Chance chance)
{
    Sunlit sunlit = sunlightOn(surface, lobes, chance);

    return sunlit.light * scatteredBy(lobes, sunlit.toward);
}

public float3 arrivingAt(Surface surface, Lobes lobes, uint candidates, inout Chance chance)
{
    float3 light = luminance(frame.sunlight) > 0.0 ? fromTheSun(surface, lobes, chance) : float3(0.0);

    if (frame.lights > 0)
    {
        light += fromTheLights(surface, lobes, candidates, chance);
    }

    return light;
}

public struct Ray
{
    public float3 from;
    public float3 along;
    public float width;
    public float spread;
    public float density;
    public bool straight;
};

public struct Along
{
    public float3 light;
    public float far;
    public float3 facing;
};

public Ray leaving(Surface surface, Lobes lobes, Scattered next, float far)
{
    Ray ray;

    ray.from = surface.leftFrom(next.passesThrough);
    ray.along = next.toward;
    ray.spread = frame.angleOfAPixel
        + (next.straight ? 0.0 : lobes.alpha * 0.25 + (next.rough ? 0.1 : 0.0));
    ray.width = frame.angleOfAPixel * far;
    ray.density = next.density;
    ray.straight = next.straight;

    return ray;
}

public Along gatheredAlong(Ray ray, uint bounces, inout Chance chance)
{
    Along found;
    float3 through = 1.0;

    found.light = 0.0;
    found.far = FARTHEST;
    found.facing = -ray.along;

    bool onlyThrough = ray.straight;

    for (uint bounce = 0; bounce <= bounces; bounce++)
    {
        Struck hit = struck(ray.from, ray.along, ray.width, chance);

        if (!hit.anything)
        {
            float3 sun = sunToward(ray.along);

            if (!ray.straight)
            {
                sun *= heeded(ray.density, 1.0 / frame.solidAngleOfTheSun);
            }

            found.light += through * (skyToward(ray.along) + sun);

            return found;
        }

        Instance instance = instances[hit.instance];
        Material material = materials[instance.material];
        Triangle triangle = triangleOf(instance, hit.triangle);
        Reached reached = reachedIn(instance, triangle, hit.between);
        float width = ray.width + ray.spread * hit.far;
        Surface surface = surfaceOf(
            reached,
            material,
            reachOf(levelAt(reached, width, ray.along)),
            -ray.along);

        if (bounce == 0)
        {
            found.far = hit.far;
            found.facing = surface.facing;
        }
        else if (onlyThrough)
        {
            found.far += hit.far;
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

                weight = heeded(
                    ray.density,
                    densityOfTheTriangle(
                        instance.firstLight + hit.triangle,
                        spanned,
                        ray.along,
                        hit.far));
            }

            found.light += through * surface.glow * weight;
        }

        if (bounce == bounces)
        {
            break;
        }

        Lobes lobes = lobesOf(surface, -ray.along);

        found.light += through * arrivingAt(surface, lobes, max(frame.candidates / 4, 1), chance);

        Scattered next = scattered(surface, lobes, chance);

        through *= next.weight;

        if (bounce >= BOUNCES_BEFORE_A_PATH_MAY_END)
        {
            float lasting = clamp(max(through.r, max(through.g, through.b)), 0.05, 1.0);

            if (chance.one() >= lasting)
            {
                break;
            }

            through /= lasting;
        }

        if (all(through <= 0.0))
        {
            break;
        }

        ray.from = surface.leftFrom(next.passesThrough);
        ray.along = next.toward;
        ray.width = width;
        ray.spread += next.straight ? 0.0 : lobes.alpha * 0.25 + (next.rough ? 0.1 : 0.0);
        ray.density = next.density;
        ray.straight = next.straight;
        onlyThrough = onlyThrough && next.straight;
    }

    return found;
}
