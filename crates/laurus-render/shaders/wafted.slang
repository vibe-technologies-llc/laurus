import shared.chance;
import shared.puffs;
import shared.shape;
import shared.slots;
import shared.viewed;
import shared.wafting;

public struct Wafting
{
    public uint emitters;
    public uint puffs;
    public uint line;
    public float nearest;
};

static const uint MOST_EMITTERS_HALVED = 9;

[[vk::push_constant]] Wafting wafting;

uint emitterOf(uint number)
{
    uint first = 0;
    uint past = wafting.emitters;

    for (uint halved = 0; halved < MOST_EMITTERS_HALVED && past - first > 1; halved++)
    {
        uint middle = (first + past) / 2;

        if (emitters[middle].firstPuff <= number)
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

uint waftedInto(uint number)
{
    uint which = emitterOf(number);
    Emitted emitter = emitters[which];
    uint birth = emitter.firstBirth + (number - emitter.firstPuff);
    Chance chance = Chance.of(uint2(birth, emitter.seed), 0, 11);
    Born born = born(emitter, number - emitter.firstPuff, chance);
    float life = emitter.life * (1.0 - emitter.varies * chance.one());
    float speed = emitter.speed * (1.0 - emitter.varies * chance.one());
    float smaller = 1.0 - emitter.varies * SMALLER_BY * chance.one();
    float spin = emitter.spin * (chance.one() * 2.0 - 1.0);
    float age = born.ago;
    float share = age / life;
    Puff puff = {};

    puff.emitter = which;

    if (age < 0.0 || share >= 1.0)
    {
        puffs[number] = puff;

        return DEAD;
    }

    Moment moment = momentAt(emitter, share);
    float ageBefore = max(age - emitter.since, 0.0);

    puff.place = placeAt(emitter, born, speed, life, age, 0.0, false);
    puff.placeBefore = placeAt(emitter, carriedBack(emitter, born), speed, life, ageBefore, age - ageBefore, true)
        + frame.movedBy;
    puff.half = moment.half * smaller;
    puff.opacity = moment.opacity;
    puff.colour = moment.colour;
    puff.glow = moment.glow;
    puff.share = share;
    puff.turned = born.turned + spin * age;

    if (emitter.streaks > 0.0)
    {
        Slowed before = Slowed.by(emitter.drag, max(age - emitter.streaks, 0.0));
        Slowed slowed = Slowed.by(emitter.drag, age);

        puff.streak = born.along * (speed * (slowed.gone - before.gone))
            + emitter.falls * (slowed.fallen - before.fallen);

        if (emitter.drag > DRAG_THE_WIND_NEEDS)
        {
            float3 carried = (emitter.laggingNow - born.lagging * slowed.left) * emitter.drag;

            puff.streak += carried * min(emitter.streaks, age);
        }
    }

    bool isSeen = puff.opacity > 0.0
        && puff.half > 0.0
        && isInView(puff.place, puff.half * CORNERS_ARE_FARTHER_BY + length(puff.streak), wafting.nearest);

    puff.opacity = isSeen ? puff.opacity : 0.0;
    puffs[number] = puff;

    return isSeen ? inLine(dot(puff.place, frame.forward), number) : DEAD;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(at) * SLOTS_OF_A_GROUP + thread;

    if (number < wafting.line)
    {
        line[number] = number < wafting.puffs ? waftedInto(number) : DEAD;
    }
}
