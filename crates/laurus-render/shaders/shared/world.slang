module world;

import generated.colour;
import shared.laidover;
import shared.viewed;
import shared.shape;

public static const uint NO_TEXTURE = 0xffffffff;
public static const uint NO_LIGHT = 0xffffffff;
public static const uint A_LAMP = 0x80000000;
public static const uint SPECULAR_AND_GLOSS = 1;
public static const uint ROUGHNESS_IN_GREEN = 2;
public static const uint CUT_BELOW = 4;
public static const uint CUT_BY_CHANCE = 8;
public static const uint IN_BT709 = 16;
public static const uint IN_DISPLAY_P3 = 32;
public static const uint SOLID = 64;
public static const uint GROUND = 128;
public static const uint WAVES = 256;
public static const uint REFLECTS_IN_COLOUR = 512;
public static const uint NOTHING_BESIDE = 0xffffffff;

static const float HELD_OF_A_SOLID = 1.0;
static const float HELD_OF_WAVES = 2.0;
static const float HELD_OF_A_LEAF = 4.0;
static const float STEPS = 32767.0;
static const uint SETS_FROM = 10;
static const uint SAMPLING_FROM = 27;
public static const uint BITS_OF_THE_SLOT = 0xffff;
static const uint FADES_FROM = 16;
static const uint IS_LEAVING = 0x00800000;
static const uint TICKS_TOLD_APART = 128;
static const uint LEVELS_FADED_FROM = 24;
static const uint MOST_LEVELS_FADED = 7;
static const float TICKS_OF_A_FADE = 20.0;
static const uint WAYS_A_TEXTURE_IS_READ = 18;
static const uint BITS_OF_A_SET = 3;
static const uint SET_OF_THE_SURFACE = 0;
static const uint SET_OF_THE_GLOW = 1;
static const uint SET_OF_THE_RELIEF = 2;
static const uint SET_OF_THE_STRENGTH = 3;
static const uint SET_OF_WHAT_IS_REFLECTED = 4;
static const uint IS_TINTED = 1;
static const uint WORDS_OF_A_TINT = 2;
static const uint WORDS_OF_A_SPOT = 2;
static const float MOST_OF_A_TEXTURE_A_PIXEL = 64.0;
static const float MOST_ALONG_ONE_WAY = 16.0;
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
static const float LEAST_LEFT_BARE = 1.0 / 512.0;
static const float REFLECTED_BY_PAINT = 0.04;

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
    public uint beside;
    public uint stillness;
    public uint thing;
    public uint clusters;
    public uint coarseFrom;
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
    public float3 reflected;
    public uint strengthTexture;
    public uint reflectedTexture;
};

[[vk::binding(1, 0)]] public StructuredBuffer<uint> heap;
[[vk::binding(2, 0)]] public StructuredBuffer<Instance> instances;
[[vk::binding(3, 0)]] public StructuredBuffer<Material> materials;
[[vk::binding(4, 0)]] public SamplerState repeated;
[[vk::binding(0, 1)]] public Texture2D<float4> textures[];
[[vk::binding(1, 1)]] SamplerState samplers[WAYS_A_TEXTURE_IS_READ];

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
    public float area;
    public float3 bulgeOver;
    public float3 bulgeUnder;
};

public struct Reach
{
    public float2 over;
    public float2 under;
    public float level;
};

struct Stream
{
    uint first;
    uint tints;
    uint sets;

    static Stream at(uint beside)
    {
        uint what = heap[beside];
        Stream stream;

        stream.first = beside + 1;
        stream.tints = (what & IS_TINTED) != 0 ? WORDS_OF_A_TINT : 0;
        stream.sets = what >> 1;

        return stream;
    }

    uint of(uint corner)
    {
        return first + corner * (tints + sets * WORDS_OF_A_SPOT);
    }

    float4 tint(uint corner)
    {
        uint at = of(corner);
        uint2 words = uint2(heap[at], heap[at + 1]);

        return float4(words.x & 0xffff, words.x >> 16, words.y & 0xffff, words.y >> 16) / 65535.0;
    }

    float2 spot(uint corner, uint set)
    {
        uint at = of(corner) + tints + (set - 1) * WORDS_OF_A_SPOT;

        return float2(asfloat(heap[at]), asfloat(heap[at + 1]));
    }
};

struct Read
{
    float2 at;
    Reach reach;
};

public struct Footprint
{
    public float3 over;
    public float3 under;
    public float metresAcross;

    public static Footprint ofAPixel(float3 over, float3 under)
    {
        Footprint footprint;

        footprint.over = over;
        footprint.under = under;
        footprint.metresAcross = -1.0;

        return footprint;
    }

    public static Footprint ofARay(float metresAcross)
    {
        Footprint footprint;

        footprint.over = 0.0;
        footprint.under = 0.0;
        footprint.metresAcross = metresAcross;

        return footprint;
    }

    public bool isOfARay()
    {
        return metresAcross >= 0.0;
    }
};

public struct Bared
{
    public uint smooth;
    public float metalness;
    public float reflects;
};

public struct Laying
{
    public float2 at;
    public Reach reach;
    public uint beside;
    public uint indices;
    public uint dressedIn;
    public float2 between;
    public float2 over;
    public float2 under;
    public float metresAcross;

    public static Laying alone(float2 at, Reach reach)
    {
        Laying laying;

        laying.at = at;
        laying.reach = reach;
        laying.beside = NOTHING_BESIDE;
        laying.indices = 0;
        laying.dressedIn = 0;
        laying.between = 0.0;
        laying.over = 0.0;
        laying.under = 0.0;
        laying.metresAcross = 0.0;

        return laying;
    }

    public static Laying onATriangle(
        Instance instance,
        uint triangle,
        float2 between,
        float2 at,
        Reach reach)
    {
        Laying laying = Laying.alone(at, reach);

        laying.beside = instance.beside;
        laying.indices = instance.indices + triangle * 3;
        laying.dressedIn = instance.material;
        laying.between = between;

        return laying;
    }

    Read by(Material material, uint use)
    {
        uint set = (material.flags >> (SETS_FROM + use * BITS_OF_A_SET)) & ((1 << BITS_OF_A_SET) - 1);
        Read read;

        read.at = at;
        read.reach = reach;

        if (set == 0 || beside == NOTHING_BESIDE)
        {
            return read;
        }

        Stream stream = Stream.at(beside);

        if (set > stream.sets)
        {
            return read;
        }

        float2 first = stream.spot(heap[indices], set);
        float2 right = stream.spot(heap[indices + 1], set) - first;
        float2 down = stream.spot(heap[indices + 2], set) - first;

        read.at = first + right * between.x + down * between.y;

        if (reach.level < 0.0)
        {
            read.reach.over = heldToATexture(right * over.x + down * over.y);
            read.reach.under = heldToATexture(right * under.x + down * under.y);
        }
        else
        {
            read.reach.level = sqrt(abs(right.x * down.y - right.y * down.x)) * metresAcross;
        }

        return read;
    }

    public Reach ofTheSurface(Material material)
    {
        return by(material, SET_OF_THE_SURFACE).reach;
    }

    public Reach ofTheGlow(Material material)
    {
        return by(material, SET_OF_THE_GLOW).reach;
    }

    public Reach ofTheRelief(Material material)
    {
        return by(material, SET_OF_THE_RELIEF).reach;
    }

    public Reach ofTheStrength(Material material)
    {
        return by(material, SET_OF_THE_STRENGTH).reach;
    }

    public Reach ofWhatIsReflected(Material material)
    {
        return by(material, SET_OF_WHAT_IS_REFLECTED).reach;
    }
};

public float2 heldToATexture(float2 stretched)
{
    float sharper = float(frame.size.y) / float(frame.shown.y);

    return clamp(stretched * sharper, -MOST_OF_A_TEXTURE_A_PIXEL, MOST_OF_A_TEXTURE_A_PIXEL);
}

public float tintedAlphaOf(Instance instance, uint corner)
{
    if (instance.beside == NOTHING_BESIDE)
    {
        return 1.0;
    }

    Stream stream = Stream.at(instance.beside);

    return stream.tints == 0 ? 1.0 : stream.tint(corner).a;
}

public Material tinted(Material material, Instance instance, uint triangle, float2 between)
{
    if (instance.beside == NOTHING_BESIDE)
    {
        return material;
    }

    Stream stream = Stream.at(instance.beside);

    if (stream.tints == 0)
    {
        return material;
    }

    uint3 corners = cornersOf(instance, triangle);

    material.colour *= stream.tint(corners.x) * (1.0 - between.x - between.y)
        + stream.tint(corners.y) * between.x
        + stream.tint(corners.z) * between.y;

    return material;
}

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
    public float strays;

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
            ? pushedOff(place - facing * strays, -facing)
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
    reached.area = area;
    reached.texelsAcross = sqrt(abs(over.x * under.y - over.y * under.x) / area);

    return reached;
}

float finestShownYet(uint texture)
{
    uint levels = (texture >> LEVELS_FADED_FROM) & MOST_LEVELS_FADED;

    if (levels == 0)
    {
        return 0.0;
    }

    float stamped = float((texture >> FADES_FROM) & (TICKS_TOLD_APART - 1));
    float since = frame.ticks - stamped;
    float gone = saturate((since < 0.0 ? since + float(TICKS_TOLD_APART) : since) / TICKS_OF_A_FADE);

    return float(levels) * ((texture & IS_LEAVING) != 0 ? gone : 1.0 - gone);
}

float widenedTo(float finest, float2 size, Reach reach)
{
    float2 over = reach.over * size;
    float2 under = reach.under * size;
    float longest = max(max(length(over), length(under)), 1e-6);
    float across = max(
        abs(over.x * under.y - over.y * under.x) / longest,
        longest / MOST_ALONG_ONE_WAY);

    return max(exp2(finest) / max(across, 1e-6), 1.0);
}

public float4 sampled(uint texture, float2 at, Reach reach)
{
    Texture2D<float4> held = textures[NonUniformResourceIndex(texture & BITS_OF_THE_SLOT)];
    SamplerState sampling = samplers[NonUniformResourceIndex(texture >> SAMPLING_FROM)];
    float finest = finestShownYet(texture);

    if (reach.level < 0.0 && finest <= 0.0)
    {
        return held.SampleGrad(sampling, at, reach.over, reach.under);
    }

    float2 size;

    held.GetDimensions(size.x, size.y);

    if (reach.level < 0.0)
    {
        float wider = widenedTo(finest, size, reach);

        return held.SampleGrad(sampling, at, reach.over * wider, reach.under * wider);
    }

    float level = log2(max(reach.level * sqrt(size.x * size.y), 1e-6));

    return held.SampleLevel(sampling, at, max(level, finest));
}

float4 sampled(uint texture, Read read)
{
    return sampled(texture, read.at, read.reach);
}

public float3 working(float3 colour, uint flags)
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

public float3 glowOf(Material material, Laying laying)
{
    float3 glow = material.glow;

    if (any(glow > 0.0) && material.glowTexture != NO_TEXTURE)
    {
        glow *= sampled(material.glowTexture, laying.by(material, SET_OF_THE_GLOW)).rgb;
    }

    return max(working(glow, material.flags), 0.0) * frame.exposure;
}

struct Looks
{
    float3 diffuse;
    float3 specular;
    float roughness;
    float metalness;
};

float3 reflectedInColour(Laying laying)
{
    Material material = materials[laying.dressedIn];
    float3 reflects = material.reflected;
    float strength = material.surface.z;

    if (material.reflectedTexture != NO_TEXTURE)
    {
        reflects *= sampled(material.reflectedTexture, laying.by(material, SET_OF_WHAT_IS_REFLECTED)).rgb;
    }

    if (material.strengthTexture != NO_TEXTURE)
    {
        strength *= sampled(material.strengthTexture, laying.by(material, SET_OF_THE_STRENGTH)).a;
    }

    return min(reflects, 1.0) * strength;
}

float2 finishIn(Material material, float4 held)
{
    return (material.flags & ROUGHNESS_IN_GREEN) != 0 ? held.gb : held.rg;
}

Looks looksOf(Material material, Laying laying)
{
    float3 colour = colourOf(material, laying.at, laying.reach).rgb;
    Looks looks;

    if ((material.flags & SPECULAR_AND_GLOSS) != 0)
    {
        float4 specular = float4(material.surface, material.gloss);

        if (material.surfaceTexture != NO_TEXTURE)
        {
            specular *= sampled(material.surfaceTexture, laying.by(material, SET_OF_THE_SURFACE));
        }

        float strongest = max(specular.r, max(specular.g, specular.b));

        looks.diffuse = colour * (1.0 - strongest);
        looks.specular = specular.rgb;
        looks.roughness = 1.0 - specular.a;
        looks.metalness = 0.0;
    }
    else
    {
        float metalness = material.surface.x;
        float roughness = material.surface.y;

        if (material.surfaceTexture != NO_TEXTURE)
        {
            float4 held = sampled(material.surfaceTexture, laying.by(material, SET_OF_THE_SURFACE));
            float2 found = finishIn(material, held);

            roughness *= found.x;
            metalness *= found.y;
        }

        looks.diffuse = colour * (1.0 - metalness);
        looks.specular = lerp(float3(material.reflects), colour, metalness);

        if ((material.flags & REFLECTS_IN_COLOUR) != 0)
        {
            looks.specular += (reflectedInColour(laying) - material.reflects) * (1.0 - metalness);
        }

        looks.roughness = roughness;
        looks.metalness = metalness;
    }

    looks.diffuse = saturate(working(looks.diffuse, material.flags));
    looks.specular = saturate(working(looks.specular, material.flags));
    looks.roughness = saturate(looks.roughness);

    return looks;
}

float3 leanedBy(Material material, Read read)
{
    float2 slope = (sampled(material.reliefTexture, read).rg * 2.0 - 1.0) * material.relief;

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

public struct Covering
{
    public uint material;
    public float turns;
};

public uint coversOf(Material material)
{
    return Ground.at(material.ground).covers;
}

public Covering coveringOf(Material material, uint index)
{
    Ground ground = Ground.at(material.ground);
    Cover cover = ground.cover(index);
    Covering covering;

    covering.material = cover.material;
    covering.turns = cover.turnsAMetre / ground.textureAMetre;

    return covering;
}

public float4 sharesOfTheCovers(Material material, Laying laying)
{
    return float4(
        sampled(material.colourTexture, laying.at, laying.reach).rg,
        sampled(material.surfaceTexture, laying.at, laying.reach).rg);
}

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
        laid.looks.metalness = 0.0;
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

    laid.looks = looksOf(material, Laying.alone(at, reach));
    laid.normal = up;

    if (material.reliefTexture == NO_TEXTURE)
    {
        return laid;
    }

    Read read;

    read.at = at;
    read.reach = reach;

    float3 leaned = leanedBy(material, read);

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

    material.flags &= ~REFLECTS_IN_COLOUR;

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

    Looks mean = looksOf(material, Laying.alone(0.5, everywhere));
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

    float3 broad = looksOf(material, Laying.alone(turned / REPEATS_IN_A_BROAD_ONE, wide)).diffuse;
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

struct Coat
{
    float3 colour;
    float3 leans;
    float2 finish;
    float4 bare;

    static Coat none()
    {
        Coat coat;

        coat.colour = 0.0;
        coat.leans = 0.0;
        coat.finish = 0.0;
        coat.bare = 1.0;

        return coat;
    }

    bool isThere()
    {
        return any(bare < 1.0);
    }

    bool hidesAll()
    {
        return all(bare < LEAST_LEFT_BARE);
    }
};

Read readOn(Decal decal, float3 within, Footprint footprint)
{
    float3 rightward = decal.rightward() * 0.5;
    float3 downward = decal.upward() * -0.5;
    Read read;

    read.at = float2(within.x, -within.y) * 0.5 + 0.5;
    read.reach.over = heldToATexture(
        float2(dot(rightward, footprint.over), dot(downward, footprint.over)));
    read.reach.under = heldToATexture(
        float2(dot(rightward, footprint.under), dot(downward, footprint.under)));
    read.reach.level = footprint.isOfARay()
        ? footprint.metresAcross * sqrt(length(rightward) * length(downward))
        : -1.0;

    return read;
}

float wideEnoughToBeSeen(Decal decal, float3 place, Footprint footprint)
{
    if (footprint.isOfARay())
    {
        return 1.0;
    }

    float across = 2.0 / max(length(decal.rightward()), length(decal.upward()));

    return saturate(across / metresOfAShownPixel(length(place)) - 1.0);
}

struct Pictured
{
    float4 colour;
    float2 finish;
    float3 leaned;
    bool isRaised;
};

Pictured picturedBy(Material material, Read read)
{
    Pictured pictured;

    pictured.colour = colourOf(material, read.at, read.reach);
    pictured.finish = 1.0;
    pictured.leaned = float3(0.0, 0.0, 1.0);
    pictured.isRaised = material.reliefTexture != NO_TEXTURE;

    if (material.surfaceTexture != NO_TEXTURE)
    {
        pictured.finish = finishIn(material, sampled(material.surfaceTexture, read));
    }

    if (pictured.isRaised)
    {
        pictured.leaned = leanedBy(material, read);
    }

    return pictured;
}

float3 leansBy(Decal decal, float3 leaned, float3 normal)
{
    float3 right = decal.rightward();
    float3 tangent = right - normal * dot(normal, right);

    tangent /= max(length(tangent), 1e-20);

    return tangent * leaned.x + cross(normal, tangent) * leaned.y + normal * (leaned.z - 1.0);
}

Coat coatOver(uint instance, Surface surface, uint smooth, Footprint footprint)
{
    float3 place = amongTheDecals(surface.place);
    Uppermost uppermost = uppermostOver(
        place,
        instances[instance].stillness,
        instances[instance].thing);
    Coat coat = Coat.none();

    for (uint found = 0; found < MOST_OVER_A_PLACE && !coat.hidesAll(); found++)
    {
        uint above = uppermost.at(found);

        if (above == 0)
        {
            break;
        }

        Decal decal = decals[above - 1];
        float3 within = decal.within(place);
        float seen = decal.faded(within.z, unfolded(unpackSnorm2x16ToFloat(smooth)))
            * wideEnoughToBeSeen(decal, surface.place, footprint);

        if (seen <= 0.0)
        {
            continue;
        }

        Material material = materials[decal.material];
        Pictured pictured = picturedBy(material, readOn(decal, within, footprint));
        float4 colour = decal.colour * pictured.colour;
        float2 finish = float2(decal.roughness, decal.metalness) * pictured.finish;
        float4 covers = decal.strengths * (seen * saturate(colour.a));

        covers.y = pictured.isRaised ? covers.y : 0.0;

        coat.colour += saturate(working(colour.rgb, material.flags)) * (coat.bare.x * covers.x);
        coat.leans += leansBy(decal, pictured.leaned, surface.normal) * (coat.bare.y * covers.y);
        coat.finish += saturate(finish) * coat.bare.zw * covers.zw;
        coat.bare *= 1.0 - covers;
    }

    return coat;
}

void wears(inout Surface surface, Coat coat, Bared bared)
{
    float metalness = bared.metalness;
    bool isMostlyMetal = metalness > 0.5;
    float3 colour = isMostlyMetal
        ? (surface.specular - bared.reflects * (1.0 - metalness)) / metalness
        : surface.diffuse / (1.0 - metalness);
    float3 reflected = isMostlyMetal
        ? float3(bared.reflects)
        : (surface.specular - colour * metalness) / (1.0 - metalness);

    colour = coat.colour + colour * coat.bare.x;
    reflected = lerp(float3(REFLECTED_BY_PAINT), reflected, coat.bare.x);
    metalness = coat.finish.y + metalness * coat.bare.w;

    surface.diffuse = saturate(colour * (1.0 - metalness));
    surface.specular = saturate(lerp(reflected, colour, metalness));
    surface.roughness = saturate(coat.finish.x + surface.roughness * coat.bare.z);
    surface.normal = normalize(surface.normal + coat.leans);
}

public void wearsItsDecals(
    inout Surface surface,
    Bared bared,
    uint instance,
    Footprint footprint,
    float3 toward)
{
    if (frame.twigsOfTheDecals == 0 || surface.transmission > 0.0 || surface.waved)
    {
        return;
    }

    Coat coat = coatOver(instance, surface, bared.smooth, footprint);

    if (coat.isThere())
    {
        wears(surface, coat, bared);
        surface.normal = leaningToward(surface.normal, toward);
    }
}

float3 leaningToward(float3 normal, float3 toward)
{
    float leaning = dot(normal, toward);

    return leaning < 1e-2 ? normalize(normal + toward * (1e-2 - leaning)) : normal;
}

public Surface surfaceOf(
    Instance instance,
    Reached reached,
    Material material,
    Laying laying,
    float3 toward,
    out Bared bared)
{
    Looks looks;
    Surface surface;

    surface.place = reached.place;
    surface.facing = reached.facing;
    surface.normal = reached.normal;
    surface.glow = glowOf(material, laying);
    surface.transmission = material.transmission;
    surface.solid = (material.flags & SOLID) != 0;
    surface.within = false;
    surface.waved = surface.solid && (material.flags & WAVES) != 0;
    surface.letsThrough = material.letsThrough;
    surface.absorbed = material.absorbed;

    if ((material.flags & GROUND) != 0)
    {
        Laid laid = groundAt(instance, reached, material, laying.reach);

        looks = laid.looks;
        surface.normal = laid.normal;
    }
    else
    {
        looks = looksOf(material, laying);

        if ((material.flags & WAVES) != 0)
        {
            Waving waving = wavesAt(reached.place.xz, laying.reach, material.relief);
            float3 leaned = float3(-waving.slope.x, 0.0, -waving.slope.y);

            surface.normal = normalize(reached.normal + (reached.normal.y < 0.0 ? -leaned : leaned));
            looks.roughness = roughenedBy(looks.roughness, waving.unseen);
        }
        else if (material.reliefTexture != NO_TEXTURE && dot(reached.tangent, reached.tangent) > 0.0)
        {
            float3 leaned = leanedBy(material, laying.by(material, SET_OF_THE_RELIEF));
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
    surface.strays = 0.0;

    float3 smooth = (material.flags & GROUND) != 0
        ? surface.normal
        : dot(reached.normal, surface.normal) < 0.0 ? -reached.normal : reached.normal;

    bared.smooth = packSnorm2x16(folded(smooth));
    bared.metalness = looks.metalness;
    bared.reflects = material.reflects;

    if (surface.waved)
    {
        surface.normal = mirroringWhatIsAbove(surface.normal, surface.facing, toward);
    }

    surface.normal = leaningToward(surface.normal, toward);

    return surface;
}
