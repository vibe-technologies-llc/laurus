import shared.buffered;
import shared.chance;
import shared.harmonics;
import shared.lighting;
import shared.puffs;
import shared.shape;
import shared.viewed;
import shared.world;

public struct Basking
{
    public uint emitters;
    public uint remembers;
};

static const uint THREADS = 64;
static const uint LOOKS = 1;
static const uint LOOKS_AT_FIRST = 8;
static const uint TRIES = 4;
static const float MOST_FRAMES_HEEDED = 64.0;
static const float SPREAD_OF_A_LOOK = 0.2;

[[vk::binding(9, 0)]] Texture2D<float4> metered;
[[vk::binding(20, 0)]] StructuredBuffer<Emitted> emitters;
[[vk::binding(21, 0)]] StructuredBuffer<Puff> puffs;
[[vk::binding(22, 0)]] StructuredBuffer<uint> line;
[[vk::binding(23, 0)]] RWStructuredBuffer<float4> gathered;
[[vk::push_constant]] Basking basking;

float mostOfALook()
{
    float ofAPath = frame.brightest / max(shownBy(metered[uint2(0, 0)].g), 1e-6);

    return min(ofAPath * float(THREADS), MOST_LIGHT);
}

bool amongThoseAlive(Emitted emitter, inout Chance chance, out float3 place)
{
    for (uint turn = 0; turn < TRIES; turn++)
    {
        uint number = emitter.firstPuff + min(uint(chance.one() * float(emitter.puffs)), emitter.puffs - 1);

        if (line[number] != DEAD)
        {
            place = puffs[number].place;

            return true;
        }
    }

    place = 0.0;

    return false;
}

Ray lookingFrom(float3 place, float3 along)
{
    Ray ray;

    ray.from = place;
    ray.along = along;
    ray.width = frame.angleOfAPixel * length(place);
    ray.spread = SPREAD_OF_A_LOOK;
    ray.density = 1.0 / (4.0 * PI);
    ray.scatteredAt = Stands.at(place, float3(0.0));
    ray.straight = true;
    ray.behind = 0.0;
    ray.inside = false;
    ray.absorbed = 0.0;
    ray.water = NO_WATER;

    return ray;
}

float3 anyWay(float2 two)
{
    float height = two.x * 2.0 - 1.0;
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = 2.0 * PI * two.y;

    return float3(out * cos(around), height, out * sin(around));
}

#ifndef LAUNCHED
groupshared float3 summed[THREADS][TERMS];
groupshared uint looked[THREADS];

void basks<let LIGHT_SEEPS : bool>(uint3 at, uint thread)
{
    if (at.x >= basking.emitters)
    {
        return;
    }

    Emitted emitter = emitters[at.x];
    Chance chance = Chance.of(uint2(thread, emitter.seed), frame.index, 13);
    float most = mostOfALook();
    bool remembers = basking.remembers != 0 && emitter.remembers != 0;
    uint looks = remembers ? LOOKS : LOOKS_AT_FIRST;
    float3 sums[TERMS];
    uint count = 0;

    for (uint term = 0; term < TERMS; term++)
    {
        sums[term] = 0.0;
    }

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
            sums[term] += found * terms.of[term];
        }

        count++;
    }

    for (uint term = 0; term < TERMS; term++)
    {
        summed[thread][term] = sums[term];
    }

    looked[thread] = count;
    GroupMemoryBarrierWithGroupSync();

    if (thread > TERMS)
    {
        return;
    }

    uint first = emitter.slot * TERMS_KEPT_OF_AN_EMITTER;
    float together = 0.0;

    for (uint one = 0; one < THREADS; one++)
    {
        together += float(looked[one]);
    }

    float had = remembers ? gathered[first + TERMS].x : 0.0;

    AllMemoryBarrierWithGroupSync();

    if (thread == TERMS)
    {
        gathered[first + TERMS] = float4(together > 0.0 ? min(had + 1.0, MOST_FRAMES_HEEDED) : had, 0.0, 0.0, 0.0);

        return;
    }

    float3 whole = 0.0;

    for (uint one = 0; one < THREADS; one++)
    {
        whole += summed[one][thread];
    }

    float3 before = had > 0.0
        ? gathered[first + thread].rgb * (frame.exposure / frame.exposureBefore)
        : float3(0.0);
    float3 now = together > 0.0 ? whole * (4.0 * PI / together) : before;

    gathered[first + thread] = float4(lerp(before, now, 1.0 / min(had + 1.0, MOST_FRAMES_HEEDED)), 0.0);
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    basks<false>(at, thread);
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void seepingMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    basks<true>(at, thread);
}
#endif
