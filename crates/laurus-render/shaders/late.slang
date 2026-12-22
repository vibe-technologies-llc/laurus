import shared.boxed;
import shared.behind;
import shared.judged;
import shared.slots;
import shared.spanned;
import shared.tallied;
import shared.viewed;

[[vk::binding(5, 0)]] StructuredBuffer<Verdict> earlier;
[[vk::binding(6, 0)]] RWStructuredBuffer<Verdict> verdicts;
[[vk::binding(7, 0)]] StructuredBuffer<float> farthest;
[[vk::binding(8, 0)]] RWStructuredBuffer<uint> seen;

Judged judgedOf(Boxed boxed, bool wasDrawn)
{
    Judged judged = {};

    if (!boxed.isThere())
    {
        return judged;
    }

    Spanned spanned = Spanned.of(boxed, frame.clipFromWorld);

    judged.isOutside = !spanned.isInView(frame.size);

    if (judged.isOutside)
    {
        return judged;
    }

    judged.isSeen = !isBehind(spanned, farthest);
    judged.isDrawn = judged.isSeen && !wasDrawn;
    judged.isHidden = !judged.isSeen && !wasDrawn;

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

    uint2 drawnBefore = earlier[group].drawn();
    Boxed boxed = boxes[group * SLOTS_OF_A_GROUP + thread];
    Judged judged = judgedOf(boxed, any((drawnBefore & bitOf(thread)) != 0));
    Said said = said(LATE, boxed, judged, group, thread);

    if (thread != 0)
    {
        return;
    }

    verdicts[group] = said.verdict;
    seen[group * 2] = said.seen.x;
    seen[group * 2 + 1] = said.seen.y;
    sumsUp(LATE, said.verdict, group);
    tells(bitsOf(drawnBefore) + bitsOf(said.verdict.drawn()), said.outside, said.hidden);
}
