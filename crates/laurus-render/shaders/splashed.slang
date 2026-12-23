import shared.chance;
import shared.coursing;
import shared.flights;
import shared.puffs;
import shared.shape;
import shared.slots;
import shared.viewed;
import shared.wafting;

public struct Splashing
{
    public uint emitter;
    public uint meeting;
    public uint firstDrop;
    public uint strikes;
    public uint each;
    public uint firstOfThem;
};

public struct Dashing
{
    public uint splashings;
    public uint drops;
    public float nearest;
};

static const uint MOST_SPLASHINGS_HALVED = 9;
static const float STARTS_OFF_BY = 1e-3;
static const uint NO_FLIGHT = 0xffffffff;

[[vk::binding(24, 0)]] StructuredBuffer<Meeting> meetings;
[[vk::binding(25, 0)]] StructuredBuffer<Splashing> splashings;
[[vk::binding(26, 0)]] StructuredBuffer<Flight> flights;
[[vk::push_constant]] Dashing dashing;

uint splashingOf(uint number)
{
    uint first = 0;
    uint past = dashing.splashings;

    for (uint halved = 0; halved < MOST_SPLASHINGS_HALVED && past - first > 1; halved++)
    {
        uint middle = (first + past) / 2;

        if (splashings[middle].firstDrop <= number)
        {
            first = middle;
        }
        else
        {
            past = middle;
        }
    }

    return first;
}

bool hasTheRoomToItself(uint first, uint past, uint apart, uint which, float struckAgo, float lasts)
{
    for (uint other = first; other < past; other += apart)
    {
        float ago = flights[other].struckAgo;
        bool isEarlier = ago > struckAgo || (ago == struckAgo && other < which);

        if (other != which && ago >= 0.0 && isEarlier && ago < struckAgo + lasts)
        {
            return false;
        }
    }

    return true;
}

uint flightThatStruck(Splashing splashing, Meeting meeting, uint strike)
{
    uint aside = (strike + splashing.strikes - splashing.firstOfThem) % splashing.strikes;
    uint first = meeting.firstFlight + aside;
    uint past = meeting.firstFlight + meeting.flights;

    for (uint one = first; one < past; one += splashing.strikes)
    {
        float ago = flights[one].struckAgo;

        if (ago >= 0.0
            && ago < meeting.splashLasts
            && hasTheRoomToItself(first, past, splashing.strikes, one, ago, meeting.splashLasts))
        {
            return one;
        }
    }

    return NO_FLIGHT;
}

uint splashedBySteps(Splashing splashing, Meeting meeting, Flight flight, uint struck, uint drop, uint puff)
{
    Course course = courses[emitters[splashing.emitter].course];
    Drifted striker;
    LetGoAt begins;
    Puff none = {};

    none.emitter = splashing.emitter;

    if (!driftedOne(emitters[meeting.emitter].course, struck, striker))
    {
        puffs[puff] = none;

        return DEAD;
    }

    begins.facing = unpackedFacing(flight.struckFacing);
    begins.stands = true;
    begins.at = flight.struckPlace + meeting.anchor + begins.facing * STARTS_OFF_BY;
    begins.ago = flight.struckAgo;
    begins.velocity = 0.0;
    begins.turn = float(drop) / float(splashing.each);
    begins.turned = float4(0.0, 0.0, 0.0, 1.0);
    begins.id = idOf(idOf(striker.id, asuint(flight.struckAt)), drop);
    begins.handed = striker.handedDown(flight.struckAt / striker.life, 0.0);

    Drifted drifted = driftedFrom(course, begins, STREAM_OF_THE_BIRTHS);

    if (drifted.from.ago >= drifted.life)
    {
        puffs[puff] = none;

        return DEAD;
    }

    return puffFrom(
        drifted.looking(drifted.from.ago / drifted.life),
        splashing.emitter,
        puff,
        shownFlying(drifted.emitter, drifted.from, drifted.life),
        drifted.life,
        drifted.smaller,
        drifted.turned + drifted.spin * drifted.from.ago,
        dashing.nearest);
}

void splashes<let BY_STEPS : bool>(uint number)
{
    Splashing splashing = splashings[splashingOf(number)];
    Meeting meeting = meetings[splashing.meeting];
    Emitted emitter = emitters[splashing.emitter];
    uint own = number - splashing.firstDrop;
    uint puff = emitter.firstPuff + own;
    uint which = flightThatStruck(splashing, meeting, own / splashing.each);

    line[puff] = DEAD;

    if (which == NO_FLIGHT)
    {
        Puff none = {};

        none.emitter = splashing.emitter;
        puffs[puff] = none;

        return;
    }

    Flight flight = flights[which];

    if (BY_STEPS && emitter.course != NO_COURSE)
    {
        line[puff] = splashedBySteps(splashing, meeting, flight, which - meeting.firstFlight, own % splashing.each, puff);

        return;
    }

    uint birth = emitters[meeting.emitter].firstBirth + (which - meeting.firstFlight);
    Chance chance = Chance.of(
        uint2(birth, emitter.seed + own % splashing.each * 65537),
        asuint(flight.struckAt),
        14);
    float3 facing = unpackedFacing(flight.struckFacing);
    float3 aside = turnedOutward(facing, anywhereIn(emitter, chance));
    Born from;

    from.along = turnedOutward(facing, alongItsSpread(emitter, chance));
    from.at = flight.struckPlace + meeting.anchor + facing * (STARTS_OFF_BY + max(-dot(aside, facing), 0.0)) + aside;
    from.ago = flight.struckAgo;
    from.turned = chance.one() * 2.0 * PI;

    float life = emitter.life * (1.0 - emitter.varies * chance.one());
    float smaller;
    float spin;

    from.along *= emitter.speed * (1.0 - emitter.varies * chance.one());
    smaller = 1.0 - emitter.varies * SMALLER_BY * chance.one();
    spin = emitter.spin * (chance.one() * 2.0 - 1.0);

    if (from.ago >= life)
    {
        Puff none = {};

        none.emitter = splashing.emitter;
        puffs[puff] = none;

        return;
    }

    from = blownFrom(emitter, from);

    Shown shown = shownFlying(emitter, from, life);

    line[puff] = puffFrom(
        emitter,
        splashing.emitter,
        puff,
        shown,
        life,
        smaller,
        from.turned + spin * from.ago,
        dashing.nearest);
}

void splashesWithin<let BY_STEPS : bool>(uint number)
{
    if (number < dashing.drops)
    {
        splashes<BY_STEPS>(number);
    }
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    splashesWithin<false>(numberOf(at) * SLOTS_OF_A_GROUP + thread);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void steppedMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    splashesWithin<true>(numberOf(at) * SLOTS_OF_A_GROUP + thread);
}
