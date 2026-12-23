import shared.asked;
import shared.boxed;
import shared.judged;
import shared.looking;
import shared.slots;
import shared.spanned;
import shared.tallied;
import shared.viewed;

[[vk::binding(5, 0)]] RWStructuredBuffer<Verdict> verdicts;
[[vk::binding(6, 0)]] StructuredBuffer<uint> seenBefore;
[[vk::binding(7, 0)]] StructuredBuffer<Looking> looking;

bool wasSeen(uint slot)
{
    return slot != STOOD_NOWHERE && (seenBefore[slot / 32] >> (slot % 32) & 1) != 0;
}

bool isInTheFrame(Boxed boxed)
{
    return Spanned.of(boxed, frame.clipFromWorld).isInView(frame.size);
}

Judged judgedOf(Boxed boxed, uint slot, uint look)
{
    Judged judged = {};

    if (!boxed.isThere())
    {
        return judged;
    }

    switch (tallying.asks)
    {
        case FOR_WHAT_WAS_SEEN:
            judged.isDrawn = wasSeen(boxed.slotBefore) && isInTheFrame(boxed);
            break;
        case FOR_WHAT_IS_IN_VIEW:
            judged.isDrawn = isInTheFrame(boxed);
            judged.isOutside = !judged.isDrawn;
            break;
        case FOR_WHAT_LAMPS_LOOK_AT:
            judged.isDrawn = slot != looking[look].leavesOut
                && Spanned.of(boxed, looking[look].clipFromWorld).isLookedAt(looking[look]);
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

    if (group >= tallying.groupsOfAll())
    {
        return;
    }

    startsOver(thread);

    uint slot = group % tallying.groups * SLOTS_OF_A_GROUP + thread;
    Boxed boxed = boxes[slot];
    Said said = said(EARLY, boxed, judgedOf(boxed, slot, group / tallying.groups), group, thread);

    if (thread != 0)
    {
        return;
    }

    verdicts[group] = said.verdict;
    sumsUp(EARLY, said.verdict, group);

    if (tallying.asks == FOR_WHAT_IS_IN_VIEW || tallying.asks == FOR_EVERYTHING)
    {
        tells(bitsOf(said.verdict.drawn()), said.outside, 0);
    }
}
