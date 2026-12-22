module probes;

import shared.shape;
import shared.world;

public static const uint TIERS = 4;
public static const uint PROBES_ACROSS_A_BLOCK = 4;
public static const uint PROBES_OF_A_BLOCK = 64;
public static const int3 BLOCKS_OF_A_WINDOW = int3(5, 3, 5);
public static const uint SLOTS_OF_A_TIER = 75;
public static const uint BLOCKS_ACROSS_THE_ATLAS = 32;
public static const uint NO_SLOT = 0xffffffff;
public static const uint TEXELS_OF_LIGHT = 8;
public static const uint TEXELS_OF_DEPTH = 16;
public static const float NITS_OF_A_UNIT = 16.0;
public static const float CELLS_REMEMBERED_AS_FAR = 3.0;

static const uint PROBES_ACROSS_A_TILE = 8;
static const float2 HALF_THE_WINDOW = float2(7.5, 3.5);
static const float CELLS_FADED_OVER = 1.0;
static const float CELLS_LIFTED = 0.2;
static const float CELLS_LIFTED_TOWARD_THE_EYE = 0.3;
static const float CELLS_SHORT_OF_A_WALL = 0.1;
static const float LEAST_FACED = 0.02;
static const float LEAST_SOUND = 1e-3;
static const float LEAST_HEARD = 0.02;
static const float LEAST_TOLD_APART = 1e-4;

public struct Tier
{
    public float3 eye;
    public float spacing;
};

public struct Lattice
{
    public Tier tier[TIERS];
    public float3 about;
    public uint tiers;
    public uint rows;
};

[[vk::binding(50, 0)]] public StructuredBuffer<Lattice> lattices;
[[vk::binding(51, 0)]] public StructuredBuffer<uint> slotsOfTheLattice;
[[vk::binding(52, 0)]] public Texture2D<float4> probesAround;
[[vk::binding(53, 0)]] public Texture2D<float4> probesAhead;
[[vk::binding(54, 0)]] public Texture2D<float2> probesFar;

public uint2 tileOfTheProbe(uint slot, uint probe)
{
    uint2 block = uint2(slot % BLOCKS_ACROSS_THE_ATLAS, slot / BLOCKS_ACROSS_THE_ATLAS);

    return block * PROBES_ACROSS_A_TILE
        + uint2(probe % PROBES_ACROSS_A_TILE, probe / PROBES_ACROSS_A_TILE);
}

public uint3 cellOfTheProbe(uint probe)
{
    return uint3(
        probe % PROBES_ACROSS_A_BLOCK,
        (probe / PROBES_ACROSS_A_BLOCK) % PROBES_ACROSS_A_BLOCK,
        probe / (PROBES_ACROSS_A_BLOCK * PROBES_ACROSS_A_BLOCK));
}

uint probeOfTheCell(uint3 cell)
{
    return cell.x + PROBES_ACROSS_A_BLOCK * (cell.y + PROBES_ACROSS_A_BLOCK * cell.z);
}

public float3 alongTheTexel(uint2 texel, uint across)
{
    float inner = float(across - 2);
    float2 at = (float2(texel) - 0.5) / inner * 2.0 - 1.0;

    if (abs(at.x) > 1.0)
    {
        at = float2(signed(at.x) * 2.0 - at.x, -at.y);
    }

    if (abs(at.y) > 1.0)
    {
        at = float2(-at.x, signed(at.y) * 2.0 - at.y);
    }

    return unfolded(at);
}

float2 onTheTile(uint2 tile, float3 along, uint across, float2 size)
{
    float inner = float(across - 2);

    return (float2(tile * across) + 1.0 + (folded(along) * 0.5 + 0.5) * inner) / size;
}

public struct Heard
{
    public float3 around;
    public float3 behind;
    public float3 ahead;
    public float skyAhead;
    public float share;
    public float beyond;

    public static Heard nothing()
    {
        Heard heard;

        heard.around = 0.0;
        heard.behind = 0.0;
        heard.ahead = 0.0;
        heard.skyAhead = 0.0;
        heard.share = 0.0;
        heard.beyond = 1.0;

        return heard;
    }
};

public struct Asked
{
    public float3 place;
    public float3 facing;
    public float3 normal;
    public float3 mirrored;
    public float3 from;
    public bool looksBehind;
    public bool looksAhead;

    public static Asked inTheAir(float3 place, float3 along)
    {
        Asked asked;

        asked.place = place;
        asked.facing = 0.0;
        asked.normal = along;
        asked.mirrored = along;
        asked.from = 0.0;
        asked.looksBehind = true;
        asked.looksAhead = false;

        return asked;
    }
};

uint slotAt(uint tier, int3 cell)
{
    int3 block = cell / int(PROBES_ACROSS_A_BLOCK);

    if (any(cell < 0) || any(block >= BLOCKS_OF_A_WINDOW))
    {
        return NO_SLOT;
    }

    return slotsOfTheLattice[tier * SLOTS_OF_A_TIER
        + uint(block.x + BLOCKS_OF_A_WINDOW.x * (block.y + BLOCKS_OF_A_WINDOW.y * block.z))];
}

float reachingFrom(uint2 tile, float3 along, float far, float spacing, float2 size)
{
    float2 held = probesFar.SampleLevel(repeated, onTheTile(tile, along, TEXELS_OF_DEPTH, size), 0.0);
    float mean = (held.x - CELLS_SHORT_OF_A_WALL) * spacing;

    if (far <= mean)
    {
        return 1.0;
    }

    float varies = max((held.y - held.x * held.x) * spacing * spacing, LEAST_TOLD_APART * spacing * spacing);
    float past = far - mean;
    float share = varies / (varies + past * past);

    return share * share * share;
}

Heard heardIn(uint index, Asked asked)
{
    Tier tier = lattices[0].tier[index];
    float3 lifted = asked.place
        + (asked.facing * CELLS_LIFTED + asked.from * CELLS_LIFTED_TOWARD_THE_EYE) * tier.spacing;
    float3 at = tier.eye + lifted / tier.spacing;
    int3 corner = int3(floor(at));
    float3 part = at - floor(at);
    Heard heard = Heard.nothing();
    float together = 0.0;
    float reached = 0.0;
    float known = 0.0;
    float2 size = float2(
        float(BLOCKS_ACROSS_THE_ATLAS * PROBES_ACROSS_A_TILE),
        float(lattices[0].rows * PROBES_ACROSS_A_TILE));

    for (uint one = 0; one < 8; one++)
    {
        int3 aside = int3(one & 1, (one >> 1) & 1, one >> 2);
        int3 cell = corner + aside;
        uint slot = slotAt(index, cell);
        float3 near = lerp(1.0 - part, part, float3(aside));
        float weight = near.x * near.y * near.z;

        if (slot == NO_SLOT || weight <= 0.0)
        {
            continue;
        }

        known += weight;

        uint2 tile = tileOfTheProbe(slot, probeOfTheCell(uint3(cell) % PROBES_ACROSS_A_BLOCK));
        float3 to = (float3(cell) - at) * tier.spacing;
        float far = max(length(to), 1e-4);
        float3 toward = to / far;
        float faced = saturate(dot(toward, asked.facing) * 0.5 + 0.5);

        weight *= asked.looksBehind ? 1.0 : faced * faced + LEAST_FACED;
        weight *= reachingFrom(tile, -toward, far, tier.spacing, size * float(TEXELS_OF_DEPTH));

        float4 around = probesAround.SampleLevel(
            repeated,
            onTheTile(tile, asked.normal, TEXELS_OF_LIGHT, size * float(TEXELS_OF_LIGHT)),
            0.0);

        reached += weight;
        weight *= max(around.a, LEAST_SOUND);
        together += weight;
        heard.around += around.rgb * weight;

        if (asked.looksBehind)
        {
            heard.behind += probesAround.SampleLevel(
                repeated,
                onTheTile(tile, -asked.normal, TEXELS_OF_LIGHT, size * float(TEXELS_OF_LIGHT)),
                0.0).rgb * weight;
        }

        if (asked.looksAhead)
        {
            float4 ahead = probesAhead.SampleLevel(
                repeated,
                onTheTile(tile, asked.mirrored, TEXELS_OF_LIGHT, size * float(TEXELS_OF_LIGHT)),
                0.0);

            heard.ahead += ahead.rgb * weight;
            heard.skyAhead += ahead.a * weight;
        }
    }

    float over = together > 0.0 ? saturate(reached / LEAST_HEARD) / together : 0.0;

    heard.around *= over;
    heard.behind *= over;
    heard.ahead *= over;
    heard.skyAhead *= over;
    heard.share = known;

    return heard;
}

public Heard heardAround(Asked asked, float unitsOfANit)
{
    Heard found = Heard.nothing();
    float left = 1.0;
    float inside = 0.0;

    for (uint index = 0; index < lattices[0].tiers; index++)
    {
        Tier tier = lattices[0].tier[index];
        float3 aside = abs(asked.place - lattices[0].about) / tier.spacing;
        float within = saturate(min(
            HALF_THE_WINDOW.x - max(aside.x, aside.z),
            HALF_THE_WINDOW.y - aside.y) / CELLS_FADED_OVER);

        if (within <= 0.0)
        {
            continue;
        }

        inside = max(inside, within);

        Heard heard = heardIn(index, asked);
        float share = left * within * heard.share;

        found.around += heard.around * share;
        found.behind += heard.behind * share;
        found.ahead += heard.ahead * share;
        found.skyAhead += heard.skyAhead * share;
        found.share += share;
        left -= share;

        if (left < 1e-3)
        {
            break;
        }
    }

    float units = unitsOfANit * NITS_OF_A_UNIT * (found.share > 0.0 ? inside / found.share : 0.0);

    found.around *= units;
    found.behind *= units;
    found.ahead *= units;
    found.skyAhead *= found.share > 0.0 ? inside / found.share : 0.0;
    found.beyond = 1.0 - inside;

    return found;
}
