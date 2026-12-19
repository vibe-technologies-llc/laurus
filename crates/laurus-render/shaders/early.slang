import shared.boxed;
import shared.judged;
import shared.slots;
import shared.tallied;

static const uint FOR_NOTHING = 0;
static const uint FOR_WHAT_WAS_SEEN = 1;
static const uint FOR_WHAT_IS_IN_VIEW = 2;
static const uint FOR_EVERYTHING = 3;

[[vk::binding(5, 0)]] RWStructuredBuffer<Verdict> verdicts;
[[vk::binding(6, 0)]] StructuredBuffer<uint> seenBefore;

bool wasSeen(uint slot)
{
    return slot != STOOD_NOWHERE && (seenBefore[slot / 32] >> (slot % 32) & 1) != 0;
}

Judged judgedOf(Boxed boxed)
{
    Judged judged = {};

    if (!boxed.isThere())
    {
        return judged;
    }

    switch (tallying.asks)
    {
        case FOR_WHAT_WAS_SEEN:
            judged.isDrawn = wasSeen(boxed.slotBefore) && Spanned.of(boxed).isInView();
            break;
        case FOR_WHAT_IS_IN_VIEW:
            judged.isDrawn = Spanned.of(boxed).isInView();
            judged.isOutside = !judged.isDrawn;
            break;
        case FOR_EVERYTHING:
            judged.isDrawn = true;
            break;
        default:
            break;
    }

    return judged;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint group = numberOf(at);

    if (group >= tallying.groups)
    {
        return;
    }

    startsOver(thread);

    Boxed boxed = boxes[group * SLOTS_OF_A_GROUP + thread];
    Said said = said(EARLY, boxed, judgedOf(boxed), group, thread);

    if (thread != 0)
    {
        return;
    }

    verdicts[group] = said.verdict;
    sumsUp(EARLY, said.verdict, group);

    if (tallying.asks >= FOR_WHAT_IS_IN_VIEW)
    {
        tells(bitsOf(said.verdict.drawn()), said.outside, 0);
    }
}
