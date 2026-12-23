import shared.chance;
import shared.flights;
import shared.puffs;
import shared.slots;
import shared.viewed;
import shared.wafting;

public struct Flying
{
    public uint meetings;
    public uint flights;
    public float nearest;
    public uint remembers;
};

static const uint MOST_MEETINGS_HALVED = 9;
static const float NEARLY_A_CUT = 1e-3;

[[vk::binding(24, 0)]] StructuredBuffer<Meeting> meetings;
[[vk::binding(25, 0)]] StructuredBuffer<Flight> flightsBefore;
[[vk::binding(26, 0)]] RWStructuredBuffer<Flight> flights;
[[vk::push_constant]] Flying flying;

uint meetingOf(uint number)
{
    uint first = 0;
    uint past = flying.meetings;

    for (uint halved = 0; halved < MOST_MEETINGS_HALVED && past - first > 1; halved++)
    {
        uint middle = (first + past) / 2;

        if (meetings[middle].firstFlight <= number)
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

void steppedOn(Thrown thrown, inout Flight flight, inout float ago)
{
    Meeting meeting = thrown.meeting;
    float ends = thrown.born.ago - thrown.life;
    uint cuts = ago > meeting.latest
        ? uint(ceil((ago - meeting.latest) / meeting.step - NEARLY_A_CUT))
        : 0;

    while (cuts > 0 && ago > ends && flight.goesOn())
    {
        cuts = (cuts - 1) / meeting.stride * meeting.stride;

        float until = max(meeting.latest + float(cuts) * meeting.step, ends);

        stretched(thrown, flight, ago, until);
        ago = until;
    }
}

void flies(uint number)
{
    Meeting meeting = meetings[meetingOf(number)];
    Emitted emitter = emitters[meeting.emitter];
    uint own = number - meeting.firstFlight;
    uint puff = emitter.firstPuff + own;
    Chance chance = Chance.of(uint2(emitter.firstBirth + own, emitter.seed), 0, 11);
    Thrown thrown;

    thrown.emitter = emitter;
    thrown.meeting = meeting;
    thrown.born = born(emitter, own, chance);
    thrown.life = emitter.life * (1.0 - emitter.varies * chance.one());
    thrown.speed = emitter.speed * (1.0 - emitter.varies * chance.one());
    thrown.smaller = 1.0 - emitter.varies * SMALLER_BY * chance.one();
    thrown.spin = emitter.spin * (chance.one() * 2.0 - 1.0);

    int before = int(own) + meeting.birthsSince;
    bool wasThere = flying.remembers != 0 && before >= 0 && before < int(meeting.flightsBefore);
    float ago = thrown.born.ago;
    Flight flight;

    if (wasThere)
    {
        flight = flightsBefore[meeting.firstFlightBefore + before];
        flight.at += meeting.anchorWent;
        flight.shown += meeting.anchorWent;
        flight.struckPlace += meeting.anchorWent;
        ago = min(ago, meeting.latest + float(meeting.steps) * meeting.step);
    }
    else
    {
        flight = begun(thrown);
    }

    if (flight.does() == RESTS)
    {
        float3 facing;

        restingPlace(thrown, flight, ago, facing);
    }

    steppedOn(thrown, flight, ago);
    flight.struckAgo = flight.struckAt >= 0.0 ? max(thrown.born.ago - flight.struckAt, 0.0) : STRUCK_NOTHING_YET;

    float share = thrown.born.ago / thrown.life;
    Flight now = flight;

    if (share < 1.0 && ago > 0.0 && now.goesOn())
    {
        stretched(thrown, now, ago, 0.0);
    }

    if (thrown.born.ago < 0.0 || share >= 1.0 || now.does() == GONE)
    {
        Puff none = {};

        none.emitter = meeting.emitter;
        flights[number] = flight;
        puffs[puff] = none;
        line[puff] = DEAD;

        return;
    }

    Shown shown = shownOf(thrown, now);
    float3 stands = shown.place - meeting.anchor;

    if (wasThere)
    {
        shown.placeBefore = flight.shown + meeting.anchor;
    }

    if (distance(shown.place, meeting.centre) > meeting.reach)
    {
        shown.left = 0.0;
    }

    flight.shown = stands;
    flights[number] = flight;
    line[puff] = puffFrom(
        emitter,
        meeting.emitter,
        puff,
        shown,
        thrown.life,
        thrown.smaller,
        thrown.born.turned + thrown.spin * shown.turnedAt,
        flying.nearest);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(at) * SLOTS_OF_A_GROUP + thread;

    if (number < flying.flights)
    {
        flies(number);
    }
}
