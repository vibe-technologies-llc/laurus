module world;

import generated.colour;
import shared.viewed;
import shared.shape;

public static const uint NO_TEXTURE = 0xffffffff;
public static const uint NO_LIGHT = 0xffffffff;
public static const uint A_LAMP = 0x80000000;
public static const uint IS_BENT = 0x80000000;
public static const uint SPECULAR_AND_GLOSS = 1;
public static const uint ROUGHNESS_IN_GREEN = 2;
public static const uint CUT_BELOW = 4;
public static const uint CUT_BY_CHANCE = 8;
public static const uint IN_BT709 = 16;
public static const uint IN_DISPLAY_P3 = 32;
public static const uint SOLID = 64;
public static const uint GROUND = 128;
public static const uint WAVES = 256;

static const float HELD_OF_A_SOLID = 1.0;
static const float HELD_OF_WAVES = 2.0;
static const float HELD_OF_A_LEAF = 4.0;
static const float STEPS = 32767.0;
static const uint WORDS_OF_A_CORNER = 5;
static const uint WORDS_OF_A_GROUND = 6;
static const uint WORDS_OF_A_COVER = 5;
static const float LEAST_UPWARD = 0.05;
static const float SIDES_PART_SHARPLY = 6.0;
static const float LEAST_SHARE_SEEN = 0.02;
static const float PIXELS_OF_A_REPEAT_UNSEEN = 12.0;
static const float PIXELS_OF_A_REPEAT_SEEN = 90.0;
static const float REPEATS_IN_A_BROAD_ONE = 11.0;
static const float REPEATS_IN_A_DRIFT = 37.0;
static const float REPEATS_IN_A_LONG_DRIFT = 131.0;
static const float BROAD_PART = 0.7;
static const float DRIFTS_BY = 0.35;
static const float TURNS_OF_A_PICTURE_LAID_OTHERWISE = 0.35;
static const float WAYS_A_PICTURE_IS_LAID = 8.0;
static const float SHARE_OF_A_PIXEL_A_WAVE_IS_SMOOTHED_OVER = 0.4;
static const float LEAST_OF_A_WAVE_SEEN = 1e-3;
static const float LEAST_ABOVE_THE_WATER = 0.01;
static const float CARRIES_THE_SHORTER_BY = 2.0;

public struct Instance
{
    public float3x4 worldFromGrid;
    public float3x4 worldFromGridBefore;
    public uint corners;
    public uint cornersBefore;
    public uint indices;
    public uint material;
    public uint firstLight;
    public uint boughs;
    public uint slotAmongTheBoughs;
};

public struct Material
{
    public float4 colour;
    public float3 surface;
    public float gloss;
    public float3 glow;
    public float relief;
    public float cutBelow;
    public float transmission;
    public uint colourTexture;
    public uint surfaceTexture;
    public uint glowTexture;
    public uint reliefTexture;
    public uint flags;
    public uint ground;
    public float3 absorbed;
    public float reflects;
    public float letsThrough;
};

[[vk::binding(1, 0)]] public StructuredBuffer<uint> heap;
[[vk::binding(2, 0)]] public StructuredBuffer<Instance> instances;
[[vk::binding(3, 0)]] public StructuredBuffer<Material> materials;
[[vk::binding(4, 0)]] public SamplerState repeated;
[[vk::binding(0, 1)]] public Texture2D<float4> textures[];

public struct Corner
{
    public float3 position;
    public float3 normal;
    public float3 tangent;
    public float handed;
    public float2 at;
};

public struct Triangle
{
    public Corner corners[3];
};

public struct Reached
{
    public float3 place;
    public float3 facing;
    public float3 normal;
    public float3 tangent;
    public float handed;
    public float2 at;
    public float texelsAcross;
    public float3 bulgeOver;
    public float3 bulgeUnder;
};

public struct Reach
{
    public float2 over;
    public float2 under;
    public float level;
};

public struct Stands
{
    public float3 place;
    public float3 facing;

    public static Stands at(float3 place, float3 facing)
    {
        Stands stands;

        stands.place = place;
        stands.facing = facing;

        return stands;
    }
};

public struct Surface
{
    public float3 place;
    public float3 facing;
    public float3 normal;
    public float3 diffuse;
    public float3 specular;
    public float roughness;
    public float3 glow;
    public float transmission;
    public bool solid;
    public bool within;
    public bool waved;
    public float letsThrough;
    public float3 absorbed;
    public float bulge;

    [mutating]
    public void transmitsAs(float packed)
    {
        float held = abs(packed);

        bool isALeaf = held >= HELD_OF_A_LEAF;

        solid = held > HELD_OF_A_SOLID && !isALeaf;
        within = packed < 0.0;
        waved = held > HELD_OF_WAVES && !isALeaf;
        transmission = isALeaf
            ? 0.0
            : held - (waved ? HELD_OF_WAVES : solid ? HELD_OF_A_SOLID : 0.0);
        letsThrough = isALeaf ? held - HELD_OF_A_LEAF : 0.0;
    }

    public float3 tintsWhatPasses()
    {
        return waved ? float3(1.0) : diffuse;
    }

    public bool mayReach(float3 toward)
    {
        return letsThrough > 0.0 || bulge > 0.0 || dot(toward, facing) > 0.0;
    }

    public bool mayBeLitFrom(float3 toward)
    {
        return !within && mayReach(toward);
    }

    public Stands stands()
    {
        return Stands.at(place, letsThrough > 0.0 ? float3(0.0) : facing);
    }

    public float3 leftFrom(bool throughIt)
    {
        return throughIt
            ? pushedOff(place, -facing)
            : pushedOff(place + facing * bulge, facing);
    }

    public float3 leftToward(float3 toward)
    {
        return leftFrom(letsThrough > 0.0 && dot(toward, facing) < 0.0);
    }
};

public float transmissionOf(Surface surface)
{
    if (surface.letsThrough > 0.0)
    {
        return HELD_OF_A_LEAF + surface.letsThrough;
    }

    float kind = surface.waved ? HELD_OF_WAVES : surface.solid ? HELD_OF_A_SOLID : 0.0;

    return (kind + surface.transmission) * (surface.within ? -1.0 : 1.0);
}

float stepped(uint word, uint shift)
{
    return max(float(int(word << (16 - shift)) >> 16) / STEPS, -1.0);
}

public float3 gridPlace(uint corners, uint index)
{
    uint at = corners + index * WORDS_OF_A_CORNER;
    uint first = heap[at];

    return float3(stepped(first, 0), stepped(first, 16), stepped(heap[at + 1], 0));
}

public float2 textureAt(uint corners, uint index)
{
    uint at = corners + index * WORDS_OF_A_CORNER;

    return float2(asfloat(heap[at + 3]), asfloat(heap[at + 4]));
}

public uint3 cornersOf(Instance instance, uint triangle)
{
    uint at = instance.indices + triangle * 3;

    return uint3(heap[at], heap[at + 1], heap[at + 2]);
}

Corner cornerOf(Instance instance, uint index)
{
    uint at = instance.corners + index * WORDS_OF_A_CORNER;
    uint turns = heap[at + 1];
    uint normal = heap[at + 2];
    float turn = float(int(turns) >> 16);
    float angle = (abs(turn) - 1.0) / (STEPS - 1.0) * 2.0 * PI - PI;
    float3 first;
    float3 second;
    Corner corner;

    corner.position = gridPlace(instance.corners, index);
    corner.normal = unfolded(float2(stepped(normal, 0), stepped(normal, 16)));

    across(corner.normal, first, second);

    corner.tangent = first * cos(angle) + second * sin(angle);
    corner.handed = signed(turn);
    corner.at = textureAt(instance.corners, index);

    return corner;
}

public Triangle triangleOf(Instance instance, uint triangle)
{
    uint3 corners = cornersOf(instance, triangle);
    Triangle read;

    read.corners[0] = cornerOf(instance, corners.x);
    read.corners[1] = cornerOf(instance, corners.y);
    read.corners[2] = cornerOf(instance, corners.z);

    return read;
}

public float3 placed(float3x4 transform, float3 position)
{
    return mul(transform, float4(position, 1.0));
}

float3 bulgeOf(float3 place, float3 corners[3], float3 normals[3], float3 weights, float side)
{
    float3 bulge = 0.0;

    for (uint corner = 0; corner < 3; corner++)
    {
        float under = min(dot(place - corners[corner], normals[corner]) * side, 0.0);

        bulge -= normals[corner] * (under * side * weights[corner]);
    }

    return bulge;
}

public Reached reachedIn(Instance instance, Triangle triangle, float2 between)
{
    float3 weights = float3(1.0 - between.x - between.y, between);
    float3x4 transform = instance.worldFromGrid;
    float3 alongX = float3(transform[0][0], transform[1][0], transform[2][0]);
    float3 alongY = float3(transform[0][1], transform[1][1], transform[2][1]);
    float3 alongZ = float3(transform[0][2], transform[1][2], transform[2][2]);
    float mirrored = signed(dot(cross(alongX, alongY), alongZ));
    float3 a = placed(transform, triangle.corners[0].position);
    float3 b = placed(transform, triangle.corners[1].position);
    float3 c = placed(transform, triangle.corners[2].position);
    float3 spanned = cross(b - a, c - a);
    float3x3 turned = float3x3(
        cross(alongY, alongZ) * mirrored,
        cross(alongZ, alongX) * mirrored,
        cross(alongX, alongY) * mirrored);
    float3 corners[3] = { a, b, c };
    float3 normals[3] = {
        normalize(mul(triangle.corners[0].normal, turned)),
        normalize(mul(triangle.corners[1].normal, turned)),
        normalize(mul(triangle.corners[2].normal, turned)) };
    float3 normal = normals[0] * weights.x + normals[1] * weights.y + normals[2] * weights.z;
    float3 tangent = triangle.corners[0].tangent * weights.x
        + triangle.corners[1].tangent * weights.y
        + triangle.corners[2].tangent * weights.z;
    float2 over = triangle.corners[1].at - triangle.corners[0].at;
    float2 under = triangle.corners[2].at - triangle.corners[0].at;
    float area = max(length(spanned), 1e-20);
    Reached reached;

    reached.place = a * weights.x + b * weights.y + c * weights.z;
    reached.facing = dot(spanned, spanned) > 0.0 ? normalize(spanned) : normals[0];
    reached.normal = dot(normal, normal) > 0.0 ? normalize(normal) : reached.facing;
    tangent = alongX * tangent.x + alongY * tangent.y + alongZ * tangent.z;
    tangent -= reached.normal * dot(reached.normal, tangent);
    reached.tangent = tangent;
    reached.handed = triangle.corners[0].handed * mirrored;
    reached.at = triangle.corners[0].at * weights.x
        + triangle.corners[1].at * weights.y
        + triangle.corners[2].at * weights.z;
    reached.bulgeOver = bulgeOf(reached.place, corners, normals, weights, 1.0);
    reached.bulgeUnder = bulgeOf(reached.place, corners, normals, weights, -1.0);
    reached.texelsAcross = sqrt(abs(over.x * under.y - over.y * under.x) / area);

    return reached;
}

public float4 sampled(uint texture, float2 at, Reach reach)
{
    Texture2D<float4> held = textures[NonUniformResourceIndex(texture)];

    if (reach.level < 0.0)
    {
        return held.SampleGrad(repeated, at, reach.over, reach.under);
    }

    float width;
    float height;

    held.GetDimensions(width, height);

    return held.SampleLevel(repeated, at, log2(max(reach.level * sqrt(width * height), 1e-6)));
}

float3 working(float3 colour, uint flags)
{
    if ((flags & IN_BT709) != 0)
    {
        return mul(WORKING_FROM_BT709, colour);
    }

    if ((flags & IN_DISPLAY_P3) != 0)
    {
        return mul(WORKING_FROM_DISPLAY_P3, colour);
    }

    return colour;
}

public float4 colourOf(Material material, float2 at, Reach reach)
{
    float4 colour = material.colour;

    if (material.colourTexture != NO_TEXTURE)
    {
        colour *= sampled(material.colourTexture, at, reach);
    }

    return colour;
}

public bool isCutAway(Material material, float2 at, Reach reach, float chance)
{
    if ((material.flags & (CUT_BELOW | CUT_BY_CHANCE)) == 0)
    {
        return false;
    }

    float alpha = colourOf(material, at, reach).a;

    return (material.flags & CUT_BELOW) != 0 ? alpha < material.cutBelow : alpha <= chance;
}

public float3 glowOf(Material material, float2 at, Reach reach)
{
    float3 glow = material.glow;

    if (any(glow > 0.0) && material.glowTexture != NO_TEXTURE)
    {
        glow *= sampled(material.glowTexture, at, reach).rgb;
    }

    return max(working(glow, material.flags), 0.0) * frame.exposure;
}

struct Looks
{
    float3 diffuse;
    float3 specular;
    float roughness;
};

Looks looksOf(Material material, float2 at, Reach reach)
{
    float3 colour = colourOf(material, at, reach).rgb;
    Looks looks;

    if ((material.flags & SPECULAR_AND_GLOSS) != 0)
    {
        float4 specular = float4(material.surface, material.gloss);

        if (material.surfaceTexture != NO_TEXTURE)
        {
            specular *= sampled(material.surfaceTexture, at, reach);
        }

        float strongest = max(specular.r, max(specular.g, specular.b));

        looks.diffuse = colour * (1.0 - strongest);
        looks.specular = specular.rgb;
        looks.roughness = 1.0 - specular.a;
    }
    else
    {
        float metalness = material.surface.x;
        float roughness = material.surface.y;

        if (material.surfaceTexture != NO_TEXTURE)
        {
            float4 held = sampled(material.surfaceTexture, at, reach);
            float2 found = (material.flags & ROUGHNESS_IN_GREEN) != 0 ? held.gb : held.rg;

            roughness *= found.x;
            metalness *= found.y;
        }

        looks.diffuse = colour * (1.0 - metalness);
        looks.specular = lerp(float3(material.reflects), colour, metalness);
        looks.roughness = roughness;
    }

    looks.diffuse = saturate(working(looks.diffuse, material.flags));
    looks.specular = saturate(working(looks.specular, material.flags));
    looks.roughness = saturate(looks.roughness);

    return looks;
}

float3 leanedBy(Material material, float2 at, Reach reach)
{
    float2 slope = (sampled(material.reliefTexture, at, reach).rg * 2.0 - 1.0) * material.relief;

    return float3(slope, max(sqrt(max(1.0 - dot(slope, slope), 0.0)), 1e-3));
}

struct Cover
{
    uint material;
    float turnsAMetre;
    float3 begins;
};

struct Ground
{
    float halfAcross;
    float3 centre;
    float textureAMetre;
    uint covers;
    uint first;

    static Ground at(uint at)
    {
        Ground ground;

        ground.halfAcross = asfloat(heap[at]);
        ground.centre = asfloat(uint3(heap[at + 1], heap[at + 2], heap[at + 3]));
        ground.textureAMetre = asfloat(heap[at + 4]);
        ground.covers = heap[at + 5];
        ground.first = at + WORDS_OF_A_GROUND;

        return ground;
    }

    Cover cover(uint index)
    {
        uint at = first + index * WORDS_OF_A_COVER;
        Cover cover;

        cover.material = heap[at];
        cover.turnsAMetre = asfloat(heap[at + 1]);
        cover.begins = asfloat(uint3(heap[at + 2], heap[at + 3], heap[at + 4]));

        return cover;
    }
};

struct Laid
{
    Looks looks;
    float3 normal;

    static Laid none()
    {
        Laid laid;

        laid.looks.diffuse = 0.0;
        laid.looks.specular = 0.0;
        laid.looks.roughness = 0.0;
        laid.normal = 0.0;

        return laid;
    }

    [mutating]
    void with(Laid other, float share)
    {
        looks.diffuse += other.looks.diffuse * share;
        looks.specular += other.looks.specular * share;
        looks.roughness += other.looks.roughness * share;
        normal += other.normal * share;
    }
};

public float scrambledAt(int2 at)
{
    uint mixed = uint(at.x) * 0x9e3779b1u + uint(at.y) * 0x85ebca77u;

    mixed = (mixed ^ (mixed >> 15)) * 0xc2b2ae3du;
    mixed ^= mixed >> 13;

    return float(mixed & 0xffffu) / 65535.0;
}

float rolling(float2 at)
{
    int2 first = int2(floor(at));
    float2 within = at - float2(first);
    float2 eased = within * within * (3.0 - 2.0 * within);

    return lerp(
        lerp(scrambledAt(first), scrambledAt(first + int2(1, 0)), eased.x),
        lerp(scrambledAt(first + int2(0, 1)), scrambledAt(first + int2(1, 1)), eased.x),
        eased.y);
}

float2 elsewhereInThePicture(float number)
{
    return float2(scrambledAt(int2(int(number), 17)), scrambledAt(int2(int(number), 71)));
}

Laid laidAt(Material material, float2 at, Reach reach, uint side, float3 up)
{
    Laid laid;

    laid.looks = looksOf(material, at, reach);
    laid.normal = up;

    if (material.reliefTexture == NO_TEXTURE)
    {
        return laid;
    }

    float3 leaned = leanedBy(material, at, reach);

    if (side == 0)
    {
        laid.normal = float3(up.x * leaned.z, up.y + leaned.y, up.z + leaned.x);
    }
    else if (side == 1)
    {
        laid.normal = float3(up.x + leaned.x, up.y * leaned.z, up.z - leaned.y);
    }
    else
    {
        laid.normal = float3(up.x + leaned.x, up.y + leaned.y, up.z * leaned.z);
    }

    return laid;
}

float2 seenAlong(uint side, float3 metres)
{
    return side == 0
        ? float2(metres.z, -metres.y)
        : side == 1 ? metres.xz : float2(metres.x, -metres.y);
}

Laid laidAlong(Ground ground, Cover cover, float3 metres, float3x3 footprint, float level, uint side, float3 up)
{
    Material material = materials[cover.material];
    float2 at = seenAlong(side, metres * cover.turnsAMetre + cover.begins);
    Reach reach;

    reach.over = seenAlong(side, footprint[0]) * cover.turnsAMetre;
    reach.under = seenAlong(side, footprint[1]) * cover.turnsAMetre;
    reach.level = level < 0.0 ? level : level * cover.turnsAMetre;

    if (level >= 0.0)
    {
        return laidAt(material, at, reach, side, up);
    }

    float2 whole = seenAlong(side, metres + ground.centre) * cover.turnsAMetre;
    float number = rolling(whole * TURNS_OF_A_PICTURE_LAID_OTHERWISE) * WAYS_A_PICTURE_IS_LAID;
    float first = floor(number);
    float other = smoothstep(0.3, 0.7, number - first);
    Laid laid = Laid.none();

    if (other < 1.0)
    {
        laid.with(
            laidAt(material, at + elsewhereInThePicture(first), reach, side, up),
            1.0 - other);
    }

    if (other > 0.0)
    {
        laid.with(
            laidAt(material, at + elsewhereInThePicture(first + 1.0), reach, side, up),
            other);
    }

    Reach everywhere;

    everywhere.over = 0.0;
    everywhere.under = 0.0;
    everywhere.level = 1.0;

    Looks mean = looksOf(material, 0.5, everywhere);
    float shown = repeatsSeen(reach);

    laid.looks.diffuse = saturate(
        lerp(mean.diffuse, laid.looks.diffuse, shown) * broadly(material, whole, reach, mean.diffuse));

    return laid;
}

float repeatsSeen(Reach reach)
{
    float across = sqrt(max(
        abs(reach.over.x * reach.under.y - reach.over.y * reach.under.x),
        1e-12));

    return smoothstep(PIXELS_OF_A_REPEAT_UNSEEN, PIXELS_OF_A_REPEAT_SEEN, 1.0 / across);
}

float3 broadly(Material material, float2 whole, Reach reach, float3 mean)
{
    float2 turned = float2(whole.x * 0.8 - whole.y * 0.6, whole.x * 0.6 + whole.y * 0.8);
    Reach wide;

    wide.over = float2(reach.over.x * 0.8 - reach.over.y * 0.6, reach.over.x * 0.6 + reach.over.y * 0.8)
        / REPEATS_IN_A_BROAD_ONE;
    wide.under = float2(
        reach.under.x * 0.8 - reach.under.y * 0.6,
        reach.under.x * 0.6 + reach.under.y * 0.8)
        / REPEATS_IN_A_BROAD_ONE;
    wide.level = reach.level;

    float3 broad = looksOf(material, turned / REPEATS_IN_A_BROAD_ONE, wide).diffuse;
    float3 against = clamp(broad / max(mean, 1e-3), 0.4, 2.2);
    float drifting = rolling(whole / REPEATS_IN_A_DRIFT) + rolling(turned / REPEATS_IN_A_LONG_DRIFT);

    return lerp(float3(1.0), against, BROAD_PART) * lerp(1.0 - DRIFTS_BY, 1.0 + DRIFTS_BY, drifting * 0.5);
}

uint largestOf(float3 of)
{
    return of.x > of.y
        ? (of.x > of.z ? 0 : 2)
        : (of.y > of.z ? 1 : 2);
}

Laid groundAt(Instance instance, Reached reached, Material material, Reach reach)
{
    Ground ground = Ground.at(material.ground);
    float3x4 grown = instance.worldFromGrid;
    float3 x = float3(grown[0][0], grown[1][0], grown[2][0]);
    float3 y = float3(grown[0][1], grown[1][1], grown[2][1]);
    float3 z = float3(grown[0][2], grown[1][2], grown[2][2]);
    float3 from = reached.place - float3(grown[0][3], grown[1][3], grown[2][3]);
    float3 metres = float3(dot(from, x), dot(from, y), dot(from, z))
        * (ground.halfAcross / max(dot(x, x), 1e-20));
    float2 lean = sampled(material.reliefTexture, reached.at, reach).rg * 2.0 - 1.0;
    float3 up = normalize(float3(
        lean.x,
        sqrt(max(1.0 - dot(lean, lean), LEAST_UPWARD * LEAST_UPWARD)),
        lean.y));
    float4 over = float4(
        sampled(material.colourTexture, reached.at, reach).rg,
        sampled(material.surfaceTexture, reached.at, reach).rg);
    bool isByARay = reach.level >= 0.0;
    float metresOfTheTexture = 1.0 / ground.textureAMetre;
    float level = isByARay ? reach.level * metresOfTheTexture : -1.0;
    float2 slope = -up.xz / up.y;
    float2 rightward = reach.over * metresOfTheTexture;
    float2 downward = reach.under * metresOfTheTexture;
    float3x3 footprint = float3x3(
        float3(rightward.x, dot(rightward, slope), rightward.y),
        float3(downward.x, dot(downward, slope), downward.y),
        float3(0.0));
    float3 sides = pow(abs(up), SIDES_PART_SHARPLY);
    Laid laid = Laid.none();
    float all = 0.0;

    sides /= sides.x + sides.y + sides.z;

    if (isByARay)
    {
        uint side = largestOf(sides);

        sides = float3(side == 0 ? 1.0 : 0.0, side == 1 ? 1.0 : 0.0, side == 2 ? 1.0 : 0.0);
    }

    for (uint index = 0; index < ground.covers; index++)
    {
        float share = index == 0
            ? saturate(1.0 - dot(over, float4(1.0)))
            : over[index - 1];

        if (share < LEAST_SHARE_SEEN)
        {
            continue;
        }

        Cover cover = ground.cover(index);

        for (uint side = 0; side < 3; side++)
        {
            if (sides[side] < LEAST_SHARE_SEEN)
            {
                continue;
            }

            laid.with(
                laidAlong(ground, cover, metres, footprint, level, side, up),
                share * sides[side]);
            all += share * sides[side];
        }
    }

    float whole = 1.0 / max(all, 1e-6);

    laid.looks.diffuse *= whole;
    laid.looks.specular *= whole;
    laid.looks.roughness *= whole;
    laid.normal = normalize(
        normalize(x) * laid.normal.x + normalize(y) * laid.normal.y + normalize(z) * laid.normal.z);

    return laid;
}

struct Waving
{
    float2 slope;
    float unseen;
};

float radiansAcross(float2 aMetre, Reach reach)
{
    return reach.level < 0.0
        ? length(float2(dot(aMetre, reach.over), dot(aMetre, reach.under)))
        : length(aMetre) * reach.level;
}

Waving wavesAt(float2 place, Reach reach, float strength)
{
    Waving waving;
    float2 carried = 0.0;

    waving.slope = 0.0;
    waving.unseen = 0.0;

    for (uint longest = 0; longest < MOST_WAVES; longest++)
    {
        float4 wave = frame.waves[longest];
        float leans = wave.w * strength;

        if (leans <= 0.0)
        {
            continue;
        }

        float aMetre = length(wave.xy);
        float2 toward = wave.xy / aMetre;
        float smoothed = radiansAcross(wave.xy, reach) * SHARE_OF_A_PIXEL_A_WAVE_IS_SMOOTHED_OVER;
        float seen = exp(-0.5 * smoothed * smoothed);

        waving.unseen += 0.5 * leans * leans * (1.0 - seen * seen);

        if (seen > LEAST_OF_A_WAVE_SEEN)
        {
            float reached = dot(wave.xy, place + carried) + wave.z;

            waving.slope += toward * (leans * seen * cos(reached));
            carried += toward * (leans * CARRIES_THE_SHORTER_BY / aMetre * sin(reached));
        }
    }

    return waving;
}

float roughenedBy(float roughness, float unseen)
{
    float alpha = roughness * roughness;

    return saturate(sqrt(sqrt(alpha * alpha + unseen)));
}

float3 mirroringWhatIsAbove(float3 normal, float3 facing, float3 toward)
{
    float3 mirrored = reflect(-toward, normal);
    float lacks = LEAST_ABOVE_THE_WATER - dot(mirrored, facing);

    return lacks > 0.0 ? normalize(toward + normalize(mirrored + facing * lacks)) : normal;
}

public Surface surfaceOf(Instance instance, Reached reached, Material material, Reach reach, float3 toward)
{
    Looks looks;
    Surface surface;

    surface.place = reached.place;
    surface.facing = reached.facing;
    surface.normal = reached.normal;
    surface.glow = glowOf(material, reached.at, reach);
    surface.transmission = material.transmission;
    surface.solid = (material.flags & SOLID) != 0;
    surface.within = false;
    surface.waved = surface.solid && (material.flags & WAVES) != 0;
    surface.letsThrough = material.letsThrough;
    surface.absorbed = material.absorbed;

    if ((material.flags & GROUND) != 0)
    {
        Laid laid = groundAt(instance, reached, material, reach);

        looks = laid.looks;
        surface.normal = laid.normal;
    }
    else
    {
        looks = looksOf(material, reached.at, reach);

        if ((material.flags & WAVES) != 0)
        {
            Waving waving = wavesAt(reached.place.xz, reach, material.relief);
            float3 leaned = float3(-waving.slope.x, 0.0, -waving.slope.y);

            surface.normal = normalize(reached.normal + (reached.normal.y < 0.0 ? -leaned : leaned));
            looks.roughness = roughenedBy(looks.roughness, waving.unseen);
        }
        else if (material.reliefTexture != NO_TEXTURE && dot(reached.tangent, reached.tangent) > 0.0)
        {
            float3 leaned = leanedBy(material, reached.at, reach);
            float3 tangent = normalize(reached.tangent);
            float3 other = cross(reached.normal, tangent) * reached.handed;

            surface.normal = normalize(
                tangent * leaned.x + other * leaned.y + reached.normal * leaned.z);
        }
    }

    surface.diffuse = looks.diffuse;
    surface.specular = looks.specular;
    surface.roughness = looks.roughness;

    if (dot(surface.facing, surface.normal) < 0.0)
    {
        surface.facing = -surface.facing;
    }

    float3 bulge = reached.bulgeOver;

    if (dot(surface.facing, toward) < 0.0)
    {
        surface.facing = -surface.facing;
        surface.normal = -surface.normal;
        surface.within = surface.solid;
        bulge = reached.bulgeUnder;
    }

    surface.bulge = max(dot(bulge, surface.facing), 0.0);

    if (surface.waved)
    {
        surface.normal = mirroringWhatIsAbove(surface.normal, surface.facing, toward);
    }

    float leaning = dot(surface.normal, toward);

    if (leaning < 1e-2)
    {
        surface.normal = normalize(surface.normal + toward * (1e-2 - leaning));
    }

    return surface;
}
