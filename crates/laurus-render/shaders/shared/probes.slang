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
public static const float CELLS_A_WALL_IS_KNOWN_WITHIN = 2.0;

static const uint PROBES_ACROSS_A_TILE = 8;
static const float2 HALF_THE_WINDOW = float2(7.5, 3.5);
static const float CELLS_FADED_OVER = 1.0;
static const float CELLS_LIFTED = 0.2;
static const float CELLS_LIFTED_TOWARD_THE_EYE = 0.3;
static const float CELLS_STOOD_TOWARD_THE_EYE = 0.5;
static const float SHARE_OF_THE_WAY_STOOD_AT_MOST = 0.95;
static const float CELLS_STEPPED_BACK = 1.5;
static const float CELLS_BEHIND_A_WALL = 0.005;
static const float SHARE_HIDDEN_AT_MOST = 1.0 / 3.0;
static const float SHARE_HIDDEN_AT_MOST_FROM_AFAR = 1e-3;
static const uint TIERS_THAT_TELL_ROOMS_APART = 2;
static const float CELLS_SHORT_OF_A_WALL = 0.1;
static const float MEAN_COSINE_OF_A_HALF = 2.0 / 3.0;
static const float LEAST_FACED = 0.02;
static const float LEAST_SOUND = 1e-3;
static const float LEAST_HEARD = 0.02;
static const float LEAST_LEFT_TO_A_COARSER_TIER = 1e-3;
static const float LEAST_TOLD_APART = 1e-4;
static const uint WALLS_OF_A_PROBE = TEXELS_OF_DEPTH * TEXELS_OF_DEPTH;
static const float STEPS_OF_A_FACING = 127.0;
static const float STEPS_AWAY = 255.0;
static const float STEPS_OF_A_WALL_IN_A_STEP_AWAY = CELLS_A_WALL_IS_KNOWN_WITHIN * STEPS_OF_A_FACING / STEPS_AWAY;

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
[[vk::binding(57, 0)]] public StructuredBuffer<uint> probesWalls;

public static const uint NO_WALL = 0xff7f7f7f;

struct Walls
{
    float4 x;
    float4 y;
    float4 z;
    float4 away;

    static Walls of(uint4 held)
    {
        Walls walls;

        walls.x = float4(held & 0xff);
        walls.y = float4((held >> 8) & 0xff);
        walls.z = float4((held >> 16) & 0xff);
        walls.away = float4(held >> 24);

        return walls;
    }

    float4 stepsBefore(float3 place)
    {
        return x * place.x + y * place.y + z * place.z
            + (away * STEPS_OF_A_WALL_IN_A_STEP_AWAY - STEPS_OF_A_FACING * (place.x + place.y + place.z));
    }
};

public uint packedWall(float3 facing, float3 at)
{
    float3 steps = round(facing * STEPS_OF_A_FACING);
    float away = round(saturate(-dot(steps, at) / (STEPS_OF_A_FACING * CELLS_A_WALL_IS_KNOWN_WITHIN)) * STEPS_AWAY);
    uint3 held = uint3(steps + STEPS_OF_A_FACING);

    return held.x | (held.y << 8) | (held.z << 16) | (uint(away) << 24);
}

public uint firstWallOf(uint slot, uint probe)
{
    return (slot * PROBES_OF_A_BLOCK + probe) * WALLS_OF_A_PROBE;
}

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
    float heed;

    public static Heard nothing()
    {
        Heard heard;

        heard.around = 0.0;
        heard.behind = 0.0;
        heard.ahead = 0.0;
        heard.skyAhead = 0.0;
        heard.share = 0.0;
        heard.beyond = 1.0;
        heard.heed = 0.0;

        return heard;
    }

    public float3 turnedBy(float forward)
    {
        float before = saturate(0.5 + forward / (2.0 * MEAN_COSINE_OF_A_HALF));

        return lerp(behind, around, before);
    }
};

public struct Asked
{
    public float3 place;
    public float3 facing;
    public float3 normal;
    public float3 mirrored;
    public float3 from;
    public float metresClear;
    public bool looksBehind;
    public bool looksAhead;
    public bool isInTheAir;

    public static Asked inTheAir(float3 place, float3 along)
    {
        Asked asked;

        asked.place = place;
        asked.facing = 0.0;
        asked.normal = along;
        asked.mirrored = along;
        asked.from = 0.0;
        asked.metresClear = 0.0;
        asked.looksBehind = true;
        asked.looksAhead = false;
        asked.isInTheAir = true;

        return asked;
    }

    float3 asBlended(float3 light)
    {
        return isInTheAir ? sqrt(light) : light;
    }

    float3 asLight(float3 blended)
    {
        return isInTheAir ? blended * blended : blended;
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

float notWalledOff(uint first, float3 place, float hiddenAtMost)
{
    float2 at = (folded(place) * 0.5 + 0.5) * float(TEXELS_OF_DEPTH - 2) + 0.5;
    uint2 corner = uint2(at);
    float2 part = at - float2(corner);
    float2 before = 1.0 - part;
    uint one = first + corner.y * TEXELS_OF_DEPTH + corner.x;
    Walls walls = Walls.of(uint4(
        probesWalls[one],
        probesWalls[one + 1],
        probesWalls[one + TEXELS_OF_DEPTH],
        probesWalls[one + TEXELS_OF_DEPTH + 1]));
    float4 hides = step(walls.stepsBefore(place), -CELLS_BEHIND_A_WALL * STEPS_OF_A_FACING);
    float hidden = dot(hides, float4(before.x * before.y, part.x * before.y, before.x * part.y, part.x * part.y));

    return saturate(1.0 - hidden / hiddenAtMost);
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

struct Stand
{
    float3 at;
    float3 inTheClear;

    static Stand besideThePlace(Tier tier, Asked asked)
    {
        Stand stand;

        stand.at = tier.eye + asked.place / tier.spacing
            + asked.facing * CELLS_LIFTED + asked.from * CELLS_LIFTED_TOWARD_THE_EYE;
        stand.inTheClear = backFrom(tier, asked, CELLS_STOOD_TOWARD_THE_EYE);

        return stand;
    }

    static Stand furtherBack(Tier tier, Asked asked)
    {
        Stand stand;

        stand.at = backFrom(tier, asked, CELLS_STEPPED_BACK);
        stand.inTheClear = stand.at;

        return stand;
    }

    static float3 backFrom(Tier tier, Asked asked, float cells)
    {
        float clear = asked.metresClear * SHARE_OF_THE_WAY_STOOD_AT_MOST;

        return tier.eye + (asked.place + asked.from * min(cells * tier.spacing, clear)) / tier.spacing;
    }
};

Heard heardFrom(Stand stand, uint index, Asked asked)
{
    float spacing = lattices[0].tier[index].spacing;
    float hiddenAtMost = index < TIERS_THAT_TELL_ROOMS_APART
        ? SHARE_HIDDEN_AT_MOST
        : SHARE_HIDDEN_AT_MOST_FROM_AFAR;
    float3 at = stand.at;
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

        uint probe = probeOfTheCell(uint3(cell) % PROBES_ACROSS_A_BLOCK);

        weight *= notWalledOff(firstWallOf(slot, probe), stand.inTheClear - float3(cell), hiddenAtMost);

        if (weight <= 0.0)
        {
            continue;
        }

        uint2 tile = tileOfTheProbe(slot, probe);
        float3 to = (float3(cell) - at) * spacing;
        float far = max(length(to), 1e-4);
        float3 toward = to / far;
        float faced = saturate(dot(toward, asked.facing) * 0.5 + 0.5);

        weight *= asked.looksBehind ? 1.0 : faced * faced + LEAST_FACED;
        weight *= reachingFrom(tile, -toward, far, spacing, size * float(TEXELS_OF_DEPTH));

        float4 around = probesAround.SampleLevel(
            repeated,
            onTheTile(tile, asked.normal, TEXELS_OF_LIGHT, size * float(TEXELS_OF_LIGHT)),
            0.0);

        reached += weight;
        weight *= max(around.a, LEAST_SOUND);
        together += weight;
        heard.around += asked.asBlended(around.rgb) * weight;

        if (asked.looksBehind)
        {
            float4 behind = probesAround.SampleLevel(
                repeated,
                onTheTile(tile, -asked.normal, TEXELS_OF_LIGHT, size * float(TEXELS_OF_LIGHT)),
                0.0);

            heard.behind += asked.asBlended(behind.rgb) * weight;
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

    heard.heed = saturate(reached / LEAST_HEARD);

    float overTogether = together > 0.0 ? 1.0 / together : 0.0;

    heard.around = asked.asLight(heard.around * overTogether) * heard.heed;
    heard.behind = asked.asLight(heard.behind * overTogether) * heard.heed;
    heard.ahead *= overTogether * heard.heed;
    heard.skyAhead *= overTogether * heard.heed;
    heard.share = known;

    return heard;
}

Heard heardIn(uint index, Asked asked)
{
    Tier tier = lattices[0].tier[index];
    Heard heard = Heard.nothing();
    uint stands = asked.metresClear > 0.0 ? 2 : 1;

    for (uint one = 0; one < stands && heard.heed < 1.0; one++)
    {
        Stand stand = one == 0 ? Stand.besideThePlace(tier, asked) : Stand.furtherBack(tier, asked);
        Heard more = heardFrom(stand, index, asked);
        float left = 1.0 - heard.heed;

        heard.around += more.around * left;
        heard.behind += more.behind * left;
        heard.ahead += more.ahead * left;
        heard.skyAhead += more.skyAhead * left;
        heard.heed += more.heed * left;
        heard.share = max(heard.share, more.share);
    }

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

        if (left < LEAST_LEFT_TO_A_COARSER_TIER)
        {
            inside = 1.0;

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
