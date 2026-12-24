implementing lighting;

static const uint STEPS_WANDERED = 8;
static const uint STEPS_AS_FORWARD_AS_IT_SEEPS = 4;
static const uint ENDS_OF_A_CHORD = 2;
static const uint FACES_MET_AT_MOST = 8;
static const float MEANS_BEYOND_A_FACE = 0.7104;
static const float ROOT_OF_THREE = 1.7320508;
static const float LEAST_STEEPNESS = 0.01;
static const float HARDLY_LOST = 0.01;
static const float LEAST_LOST = 1e-4;
static const float STRAIGHTEST_TOLD = 0.02;
static const float WHOLLY_TOLD = 0.1;
static const float EVEN_ENOUGH = 1e-3;
static const float HARDLY_STAYS = 1e-3;
static const float LEAST_SHARE_OF_EITHER = 0.1;
static const float TURNS_OF_WHAT_IS_WHITE = 0.75;
static const float MOST_LOST_TOLD = 40.0;
static const float MOST_TURNS_TOLD = 1e6;
public static const float LEAST_GIVEN_BACK = 1e-3;

struct Stuff
{
    float3 turnsAMetre;
    float3 absorbsAMetre;
    float3 losesAMetre;
    float3 beyondAFace;
    float forward;

    static Stuff of(Seeping seeping)
    {
        float3 back = seeping.givesBack;
        float3 kept = max(4.09712 + 4.20863 * back - sqrt(9.59217 + 41.6808 * back + 17.7126 * back * back), 0.0);
        Stuff stuff;

        stuff.turnsAMetre = (1.0 - kept * kept) / seeping.metres;
        stuff.absorbsAMetre = kept * kept / seeping.metres;
        stuff.losesAMetre = kept * ROOT_OF_THREE / seeping.metres;
        stuff.beyondAFace = seeping.metres * MEANS_BEYOND_A_FACE;
        stuff.forward = seeping.forward;

        return stuff;
    }
};

struct Emerging
{
    bool isAny;
    float far;
    Struck hit;
    Reached reached;
    float3 outward;

    static Emerging nowhere()
    {
        Emerging emerging = {};

        emerging.isAny = false;
        emerging.far = WITHOUT_END;

        return emerging;
    }

    float3 pastTheFace(Stuff stuff, float3 along)
    {
        return far + stuff.beyondAFace / max(abs(dot(outward, along)), LEAST_STEEPNESS);
    }
};

struct Within
{
    uint instance;
    bool isFromBehind;
    uint shells;

    static Within of(uint instance, Seeping seeping)
    {
        Within within;

        within.instance = instance;
        within.isFromBehind = seeping.isFromBehind;
        within.shells = 0;

        return within;
    }

    Struck facedBeyond(float3 from, float3 along, float nearest, float farthest, inout Chance chance)
    {
        RayQuery<RAY_FLAG_NONE> query;
        RayDesc ray;

        ray.Origin = from;
        ray.Direction = along;
        ray.TMin = nearest;
        ray.TMax = farthest;

        castsARay();
        query.TraceRayInline(traced, RAY_FLAG_NONE, LETS_LIGHT_SEEP, ray);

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

        return committedTo(query);
    }

    [mutating]
    Emerging emergingAlong(float3 from, float3 along, float farthest, inout Chance chance)
    {
        float nearest = 0.0;

        for (uint met = 0; met < FACES_MET_AT_MOST; met++)
        {
            Struck hit = facedBeyond(from, along, nearest, farthest, chance);

            if (!hit.anything)
            {
                break;
            }

            nearest = past(hit.far);

            if (!isOfOneThing(instance, hit.instance))
            {
                continue;
            }

            Instance held = instances[hit.instance];
            Reached reached = reachedIn(held, triangleOf(held, hit.triangle), hit.between);
            bool isTurned = (dot(reached.facing, reached.normal) < 0.0) != isFromBehind;
            float3 outward = isTurned ? -reached.facing : reached.facing;

            if (dot(outward, along) <= 0.0)
            {
                shells++;

                continue;
            }

            if (shells > 0)
            {
                shells--;

                continue;
            }

            Emerging emerging;

            emerging.isAny = true;
            emerging.far = hit.far;
            emerging.hit = hit;
            emerging.reached = reached;
            emerging.outward = outward;

            return emerging;
        }

        return Emerging.nowhere();
    }
};

float turnedAhead(float forward, float picked)
{
    if (abs(forward) < EVEN_ENOUGH)
    {
        return 1.0 - 2.0 * picked;
    }

    float part = (1.0 - forward * forward) / (1.0 + forward - 2.0 * forward * picked);

    return clamp((1.0 + forward * forward - part * part) / (2.0 * forward), -1.0, 1.0);
}

float3 turnedFrom(float3 along, float ahead, float around)
{
    float aside = sqrt(max(1.0 - ahead * ahead, 0.0));

    return normalize(turnedTo(
        along,
        float3(aside * cos(2.0 * PI * around), aside * sin(2.0 * PI * around), ahead)));
}

float3 rising(float3 lost)
{
    return lost / tanh(max(lost, LEAST_LOST));
}

float3 keptUnderAFlatFace(float3 toTheFace)
{
    return (1.0 + toTheFace) * exp(-toTheFace);
}

float3 keptInASlab(float3 toTheFace, float3 toTheOther)
{
    float3 other = max(toTheOther, LEAST_LOST);
    float3 whole = toTheFace + other;
    float3 kept = exp(-toTheFace) * (1.0 - exp(-2.0 * other)) / (1.0 - exp(-2.0 * whole))
        * (1.0 - rising(other) + rising(whole)) * whole / other;

    return select(whole < HARDLY_LOST, float3(1.0), kept);
}

float3 keptInABall(float3 toTheFace, float3 toTheOther)
{
    float3 lost = clamp(toTheFace, LEAST_LOST, MOST_LOST_TOLD);
    float3 flat = keptUnderAFlatFace(toTheFace);

    return lerp(flat, lost / sinh(lost), min(toTheFace / max(toTheOther, LEAST_LOST), 1.0));
}

float roundnessBetween(Emerging one, Emerging other, float3 along)
{
    float steep = abs(dot(one.outward, along));
    float otherSteep = abs(dot(other.outward, along));
    float cosine = 0.5 * (steep + otherSteep);
    float sine = sqrt(max(1.0 - cosine * cosine, 0.0));
    float turned = saturate(length(one.outward + other.outward) / max(2.0 * sine, STRAIGHTEST_TOLD));
    float alike = min(steep, otherSteep) / max(max(steep, otherSteep), LEAST_STEEPNESS);

    return alike * lerp(1.0, turned, smoothstep(STRAIGHTEST_TOLD, WHOLLY_TOLD, sine));
}

float3 sharesOf(float3 through)
{
    return through / max(through.r + through.g + through.b, 1e-20);
}

uint colourPicked(float3 shares, float picked)
{
    return picked < shares.r ? 0 : picked < shares.r + shares.g ? 1 : 2;
}

public void isLeftWhite(inout Surface surface)
{
    surface.diffuse = 1.0;
    surface.specular = 0.0;
    surface.roughness = 1.0;
    surface.glow = 0.0;
    surface.letsThrough = 0.0;
    surface.sheen = 0;
    surface.seeps = 0;
    surface.polish = 0;
}

void emergesAt(inout Surface surface, Emerging emerging, float3 along, float width)
{
    Instance held = instances[emerging.hit.instance];
    Material material = materials[held.material];
    Reached reached = emerging.reached;
    float3 normal = normalOf(reached, material, layingAlong(held, emerging.hit, reached, width, along));
    bool isOver = dot(reached.normal, emerging.outward) >= 0.0;

    surface.place = reached.place;
    surface.facing = emerging.outward;
    surface.normal = dot(normal, emerging.outward) < 0.0 ? -normal : normal;
    surface.bulge = max(dot(isOver ? reached.bulgeOver : reached.bulgeUnder, emerging.outward), 0.0);
    surface.strays = 0.0;
}

float3 wanders(uint instance, inout Surface surface, float width, inout Chance chance)
{
    Seeping seeping = Seeping.of(surface.seeps);
    Stuff stuff = Stuff.of(seeping);
    float2 entered = chance.two();
    float3 place = surface.leftFrom(true);
    float3 along = turnedFrom(-surface.facing, sqrt(1.0 - entered.y), entered.x);
    float3 through = 1.0;
    Within within = Within.of(instance, seeping);

    float3 onward = 0.0;
    Within before = within;
    Emerging ahead = Emerging.nowhere();
    Emerging behind = Emerging.nowhere();

    for (uint cast = 0; cast < STEPS_WANDERED + ENDS_OF_A_CHORD; cast++)
    {
        bool isAStep = cast < STEPS_WANDERED;
        bool goesAhead = cast == STEPS_WANDERED;
        float forward = cast < STEPS_AS_FORWARD_AS_IT_SEEPS ? stuff.forward : 0.0;
        float3 turns = stuff.turnsAMetre / (1.0 - forward);
        float3 lost = turns + stuff.absorbsAMetre;
        float3 shares = sharesOf(through);
        float3 toward = along;
        float farthest = WITHOUT_END;

        if (isAStep)
        {
            farthest = -log(1.0 - chance.one()) / lost[colourPicked(shares, chance.one())];
        }
        else if (goesAhead)
        {
            float2 two = chance.two();

            onward = turnedFrom(along, 1.0 - 2.0 * two.x, two.y);
            before = within;
            toward = onward;
        }
        else
        {
            within = before;
            toward = -onward;
        }

        Emerging emerging = within.emergingAlong(place, toward, farthest, chance);

        if (!isAStep)
        {
            if (goesAhead)
            {
                ahead = emerging;
            }
            else
            {
                behind = emerging;
            }

            continue;
        }

        float3 passed = exp(-lost * (emerging.isAny ? emerging.far : farthest));

        if (emerging.isAny)
        {
            emergesAt(surface, emerging, along, width);

            return through * passed / dot(shares, passed);
        }

        through *= turns * passed / dot(shares, lost * passed);

        if (all(through <= 0.0))
        {
            return 0.0;
        }

        float2 two = chance.two();

        place += along * farthest;
        along = turnedFrom(along, turnedAhead(forward, two.x), two.y);
    }

    if (!ahead.isAny && !behind.isAny)
    {
        float beneath = max(dot(surface.place - place, surface.facing), 0.0);

        return through * exp(-stuff.losesAMetre * (beneath + stuff.beyondAFace));
    }

    bool isBetweenTwo = ahead.isAny && behind.isAny;
    float3 toTheOneAhead = ahead.pastTheFace(stuff, onward);
    float3 toTheOneBehind = behind.pastTheFace(stuff, onward);
    float3 oftenAhead = isBetweenTwo
        ? toTheOneBehind / (toTheOneAhead + toTheOneBehind)
        : ahead.isAny ? float3(1.0) : float3(0.0);
    float drawnAhead = dot(sharesOf(through), oftenAhead);
    bool goesAhead = chance.one() < drawnAhead;

    through *= goesAhead ? oftenAhead / drawnAhead : (1.0 - oftenAhead) / (1.0 - drawnAhead);

    float3 lostToTheFace = stuff.losesAMetre * (goesAhead ? toTheOneAhead : toTheOneBehind);

    if (isBetweenTwo)
    {
        float3 lostToTheOther = stuff.losesAMetre * (goesAhead ? toTheOneBehind : toTheOneAhead);

        through *= lerp(
            keptInASlab(lostToTheFace, lostToTheOther),
            keptInABall(lostToTheFace, lostToTheOther),
            roundnessBetween(ahead, behind, onward));
    }
    else
    {
        through *= keptUnderAFlatFace(lostToTheFace);
    }

    if (goesAhead)
    {
        emergesAt(surface, ahead, onward, width);
    }
    else
    {
        emergesAt(surface, behind, onward, width);
    }

    return through;
}

public float goesStraightThrough(uint instance, inout Surface surface, float width, inout Chance chance)
{
    Within within = Within.of(instance, Seeping.of(surface.seeps));
    float3 along = -surface.facing;
    Emerging emerging = within.emergingAlong(surface.leftFrom(true), along, WITHOUT_END, chance);

    if (emerging.isAny)
    {
        emergesAt(surface, emerging, along, width);
    }

    return emerging.far;
}

public struct Passage
{
    public float3 givesBack;
    public float3 letsThrough;

    public static Passage over(Seeping seeping, float metres)
    {
        float3 back = clamp(seeping.givesBack, LEAST_GIVEN_BACK, 1.0);
        float3 mean = (1.0 / back + back) * 0.5;
        float3 apart = (1.0 / back - back) * 0.5;
        float3 loses = Stuff.of(seeping).losesAMetre;
        float3 turnsAMetre = select(apart > HARDLY_LOST, loses / max(apart, HARDLY_LOST), TURNS_OF_WHAT_IS_WHITE / seeping.metres);
        float3 turns = min(turnsAMetre * metres, MOST_TURNS_TOLD);
        float3 lost = min(apart * turns, MOST_LOST_TOLD);
        float3 rises = select(lost > EVEN_ENOUGH, sinh(lost) / max(apart, 1e-9), turns);
        float3 over = 1.0 / (mean * rises + cosh(lost));
        Passage passage;

        passage.givesBack = rises * over / back;
        passage.letsThrough = over / back;

        return passage;
    }
};

public float3 leavesElsewhere(uint instance, inout Surface surface, float width, inout Chance chance)
{
    float3 through = wanders(instance, surface, width, chance);

    isLeftWhite(surface);

    return through;
}

public float3 maySeep(
    uint instance,
    inout Surface surface,
    inout Lobes lobes,
    float width,
    inout Chance chance)
{
    if (!surface.letsLightSeep())
    {
        return 1.0;
    }

    Seeping seeping = Seeping.of(surface.seeps);
    float3 passes = passedBeneath(surface, lobes.from);
    float seeps = luminance(seeping.givesBack * passes) * seeping.share;
    float stays = luminance(lobes.diffuse + 1.0 - passes);
    float often = stays <= seeps * HARDLY_STAYS
        ? 1.0
        : clamp(seeps / (seeps + stays), LEAST_SHARE_OF_EITHER, 1.0 - LEAST_SHARE_OF_EITHER);

    if (chance.one() >= often)
    {
        return 1.0 / (1.0 - often);
    }

    float3 through = leavesElsewhere(instance, surface, width, chance);

    lobes = lobesOf(surface, surface.normal);

    return through * passes * (seeping.share / often);
}
