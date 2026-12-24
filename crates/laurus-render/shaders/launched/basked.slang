#define LAUNCHED
#include "../basked.slang"

void basks<let LIGHT_SEEPS : bool>()
{
    uint launched = DispatchRaysIndex().x;
    uint at = launched / THREADS;

    if (launched % THREADS != 0 || at >= basking.emitters)
    {
        return;
    }

    Emitted emitter = emitters[at];
    float most = mostOfALook();
    bool remembers = basking.remembers != 0 && emitter.remembers != 0;
    uint looks = remembers ? LOOKS : LOOKS_AT_FIRST;
    float3 whole[TERMS];
    float together = 0.0;

    for (uint term = 0; term < TERMS; term++)
    {
        whole[term] = 0.0;
    }

    for (uint thread = 0; thread < THREADS; thread++)
    {
        Chance chance = Chance.of(uint2(thread, emitter.seed), frame.index, 13);

        for (uint look = 0; look < looks; look++)
        {
            float3 place;
            float3 along = anyWay(chance.two());

            if (!amongThoseAlive(emitter, chance, place))
            {
                continue;
            }

            bool isAtTheSun = dot(along, frame.towardTheSun) >= frame.cosineOfTheSun;
            float3 found = isAtTheSun
                ? float3(0.0)
                : sound(gatheredAlong<LIGHT_SEEPS>(lookingFrom(place, along), frame.bounces, chance).light, most);
            Terms terms = Terms.toward(along);

            for (uint term = 0; term < TERMS; term++)
            {
                whole[term] += found * terms.of[term];
            }

            together += 1.0;
        }
    }

    uint first = emitter.slot * TERMS_KEPT_OF_AN_EMITTER;
    float had = remembers ? gathered[first + TERMS].x : 0.0;

    for (uint term = 0; term < TERMS; term++)
    {
        float3 before = had > 0.0
            ? gathered[first + term].rgb * (frame.exposure / frame.exposureBefore)
            : float3(0.0);
        float3 now = together > 0.0 ? whole[term] * (4.0 * PI / together) : before;

        gathered[first + term] = float4(
            lerp(before, now, 1.0 / min(had + 1.0, MOST_FRAMES_HEEDED)),
            0.0);
    }

    gathered[first + TERMS] = float4(
        together > 0.0 ? min(had + 1.0, MOST_FRAMES_HEEDED) : had,
        0.0,
        0.0,
        0.0);
}

[shader("raygeneration")]
void computeMain()
{
    basks<false>();
}

[shader("raygeneration")]
void seepingMain()
{
    basks<true>();
}
