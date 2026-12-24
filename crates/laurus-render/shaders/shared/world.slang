module world;

import generated.colour;
import shared.clusters;
import shared.foam;
import shared.viewed;
import shared.shape;
import shared.swelling;
import shared.rings;
import shared.surf;
import shared.running;
import shared.ruffled;

__include coding;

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
public static const uint RUNS = 1 << 25;
public static const uint CUT_BY_CODE = 1 << 27;
public static const uint UNCOMMON = 1 << 28;
public static const uint SEEPS = 1 << 29;
public static const uint NOTHING_BESIDE = 0xffffffff;

static const float HELD_OF_A_SOLID = 1.0;
static const float HELD_OF_WAVES = 2.0;
static const float HELD_OF_A_LEAF = 4.0;
static const float STEPS = 32767.0;
static const float FOAM_GIVES_BACK = 0.8;
static const float FOAM_IS_AS_ROUGH_AS = 0.7;
static const float FOAM_HIDES_AT_MOST = 0.98;
static const float FOAM_HIDES_FROM_BENEATH = 0.5;
static const uint SETS_FROM = 10;
public static const uint SAMPLING_FROM = 27;
public static const uint BITS_OF_THE_SLOT = 0xffff;
static const uint FADES_FROM = 16;
static const uint IS_LEAVING = 0x00800000;
static const uint TICKS_TOLD_APART = 128;
static const uint LEVELS_FADED_FROM = 24;
static const uint MOST_LEVELS_FADED = 7;
static const float TICKS_OF_A_FADE = 20.0;
public static const uint WAYS_A_TEXTURE_IS_READ = 18;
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
static const float STEPS_OF_A_BYTE = 255.0;
static const uint BITS_OF_A_BYTE = 8;
static const uint BITS_OF_THREE_BYTES = 0xffffff;
static const uint WORDS_AN_UNCOMMON_ONE_HAS_LEFT = 11;
static const float FEWEST_METRES_SEEPED = 1e-6;
static const float DOUBLINGS_OF_THE_METRES_SEEPED = 26.0;
static const uint BITS_OF_THE_METRES_SEEPED = 9;
static const uint BITS_OF_HOW_FORWARD_IT_SEEPS = 5;
static const uint BITS_OF_THE_SHARE_THAT_SEEPS = 7;
static const uint SHARE_THAT_SEEPS_FROM = 24;
static const uint SEEPS_FROM_BEHIND = 1u << 31;
static const uint ROOTS_OF_WHAT_IS_GIVEN_BACK = 0xffffff;
static const float MOST_FORWARD_IT_SEEPS = 0.93;
static const float WIDTHS_SEEPED_UNSEEN = 1.0 / 32.0;
static const float WIDTHS_SEEPED_WHOLLY_SEEN = 1.0 / 8.0;
static const uint BITS_OF_A_COAT = 7;
static const uint BITS_OF_THE_ROUGHNESS_OF_A_COAT = 8;
static const uint BITS_OF_A_GRAIN = 7;
static const uint BITS_OF_THE_TURN_OF_A_GRAIN = 8;
static const uint FINER_BITS_OF_THE_TURN_OF_A_GRAIN = 6;
static const uint BITS_OF_A_COAT_LEANING_OVER_A_GRAIN = 13;
static const uint FINER_TURN_FROM = 2 * BITS_OF_A_COAT_LEANING_OVER_A_GRAIN;
static const uint TURNS_OF_A_GRAIN = 1u << (BITS_OF_THE_TURN_OF_A_GRAIN + FINER_BITS_OF_THE_TURN_OF_A_GRAIN);
static const uint ROUGHNESS_OF_A_COAT_FROM = BITS_OF_A_COAT;
static const uint GRAIN_FROM = ROUGHNESS_OF_A_COAT_FROM + BITS_OF_THE_ROUGHNESS_OF_A_COAT;
static const uint TURN_OF_A_GRAIN_FROM = GRAIN_FROM + BITS_OF_A_GRAIN;
static const uint TURNS_ABOUT_THE_UNDERSIDE = 1u << 30;
static const uint HOLDS_THE_ROUGHNESS_BENEATH = 1u << 31;
static const float LEAST_ALONG = 1e-6;
static const float AS_GOOD_AS_ONE = 1e-4;

public static const uint SHINES_AS_A_LAMP = 0x80000000;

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
    public uint occlusionTexture;
    public float occlusion;
    public float4 laid;
};

public struct Uncommon
{
    public float3 sheen;
    public float sheenRoughness;
    public uint sheenTexture;
    public uint sheenRoughnessTexture;
    public uint sets;
    public float3 metresSeeped;
    public float shareThatSeeps;
    public float seepsForward;
    public uint metresSeepedTexture;
    public uint shareThatSeepsTexture;
    public uint seepsForwardTexture;
    public float coat;
    public float coatRoughness;
    public uint coatTexture;
    public uint coatRoughnessTexture;
    public uint coatReliefTexture;
    public float coatRelief;
    public float grain;
    public float2 grainTurned;
    public uint grainTexture;
    uint left[WORDS_AN_UNCOMMON_ONE_HAS_LEFT];

    uint setOf(uint use)
    {
        return (sets >> (use * BITS_OF_A_SET)) & ((1 << BITS_OF_A_SET) - 1);
    }

    public uint setOfTheSheen()
    {
        return setOf(0);
    }

    public uint setOfItsRoughness()
    {
        return setOf(1);
    }

    public uint setOfTheMetresSeeped()
    {
        return setOf(2);
    }

    public uint setOfTheShareThatSeeps()
    {
        return setOf(3);
    }

    public uint setOfHowForwardItSeeps()
    {
        return setOf(4);
    }

    public uint setOfTheCoat()
    {
        return setOf(5);
    }

    public uint setOfTheRoughnessOfTheCoat()
    {
        return setOf(6);
    }

    public uint setOfTheReliefOfTheCoat()
    {
        return setOf(7);
    }

    public uint setOfTheGrain()
    {
        return setOf(8);
    }
};

float ofAStep(uint word, uint from, uint bits)
{
    uint most = (1u << bits) - 1;

    return float((word >> from) & most) / float(most);
}

uint toAStep(float share, uint from, uint bits)
{
    return uint(round(saturate(share) * float((1u << bits) - 1))) << from;
}

public struct Polish
{
    public float coat;
    public float coatRoughness;
    public float3 coatNormal;
    public float grain;
    public float3 along;

    public static Polish none(float3 normal)
    {
        Polish polish;

        polish.coat = 0.0;
        polish.coatRoughness = 0.0;
        polish.coatNormal = normal;
        polish.grain = 0.0;
        polish.along = 0.0;

        return polish;
    }

    public static Polish of(uint2 packed, float3 normal)
    {
        float3 first;
        float3 second;

        acrossFrom((packed.y & TURNS_ABOUT_THE_UNDERSIDE) != 0 ? -1.0 : 1.0, normal, first, second);

        uint coarse = (packed.y >> TURN_OF_A_GRAIN_FROM) & ((1u << BITS_OF_THE_TURN_OF_A_GRAIN) - 1);
        uint turns = (coarse << FINER_BITS_OF_THE_TURN_OF_A_GRAIN) | (packed.x >> FINER_TURN_FROM);
        float turned = PI * float(turns) / float(TURNS_OF_A_GRAIN);
        Polish polish;

        polish.coat = ofAStep(packed.y, 0, BITS_OF_A_COAT);
        polish.coatRoughness = ofAStep(
            packed.y,
            ROUGHNESS_OF_A_COAT_FROM,
            BITS_OF_THE_ROUGHNESS_OF_A_COAT);
        polish.grain = ofAStep(packed.y, GRAIN_FROM, BITS_OF_A_GRAIN);
        polish.coatNormal = polish.coat > 0.0 ? leaningOf(packed.x, polish.grain > 0.0) : normal;
        polish.along = first * cos(turned) + second * sin(turned);

        return polish;
    }

    public static float roughnessBeneath(uint2 packed)
    {
        return (packed.y & HOLDS_THE_ROUGHNESS_BENEATH) != 0
            ? ofAStep(packed.y, ROUGHNESS_OF_A_COAT_FROM, BITS_OF_THE_ROUGHNESS_OF_A_COAT)
            : 0.0;
    }

    static float3 leaningOf(uint packed, bool overAGrain)
    {
        if (!overAGrain)
        {
            return unfolded(unpackSnorm2x16ToFloat(packed));
        }

        float2 held = float2(
            ofAStep(packed, 0, BITS_OF_A_COAT_LEANING_OVER_A_GRAIN),
            ofAStep(packed, BITS_OF_A_COAT_LEANING_OVER_A_GRAIN, BITS_OF_A_COAT_LEANING_OVER_A_GRAIN));

        return unfolded(held * 2.0 - 1.0);
    }

    uint leaningPacked(bool overAGrain)
    {
        float2 leans = folded(normalize(coatNormal));

        if (!overAGrain)
        {
            return packSnorm2x16(leans);
        }

        float2 held = leans * 0.5 + 0.5;

        return toAStep(held.x, 0, BITS_OF_A_COAT_LEANING_OVER_A_GRAIN)
            | toAStep(held.y, BITS_OF_A_COAT_LEANING_OVER_A_GRAIN, BITS_OF_A_COAT_LEANING_OVER_A_GRAIN);
    }

    uint2 turnedAbout(float3 normal)
    {
        float side = normal.z >= 0.0 ? 1.0 : -1.0;
        float3 first;
        float3 second;

        acrossFrom(side, normal, first, second);

        float turned = atan2(dot(along, second), dot(along, first)) / PI;
        uint turns = uint(round((turned - floor(turned)) * float(TURNS_OF_A_GRAIN))) & (TURNS_OF_A_GRAIN - 1);
        uint coarse = turns >> FINER_BITS_OF_THE_TURN_OF_A_GRAIN;

        return uint2(
            turns << FINER_TURN_FROM,
            (coarse << TURN_OF_A_GRAIN_FROM) | (side < 0.0 ? TURNS_ABOUT_THE_UNDERSIDE : 0));
    }

    public uint2 packedAbout(float3 normal)
    {
        float3 lies = along - normal * dot(along, normal);
        uint coated = toAStep(coat, 0, BITS_OF_A_COAT);
        uint grained = dot(lies, lies) > LEAST_ALONG ? toAStep(grain, GRAIN_FROM, BITS_OF_A_GRAIN) : 0;
        uint2 packed = 0;

        if (coated != 0)
        {
            packed.x = leaningPacked(grained != 0);
            packed.y = coated | toAStep(
                coatRoughness,
                ROUGHNESS_OF_A_COAT_FROM,
                BITS_OF_THE_ROUGHNESS_OF_A_COAT);
        }

        if (grained != 0)
        {
            packed |= turnedAbout(normal);
            packed.y |= grained;
        }

        return packed;
    }
};

public struct Seeping
{
    public float3 metres;
    public float forward;
    public float3 givesBack;
    public float share;
    public bool isFromBehind;

    public float3 gives()
    {
        return givesBack * share;
    }

    public float farthest()
    {
        return max(metres.r, max(metres.g, metres.b));
    }

    public static Seeping of(uint2 packed)
    {
        float3 doublings = float3(
            ofAStep(packed.x, 0, BITS_OF_THE_METRES_SEEPED),
            ofAStep(packed.x, BITS_OF_THE_METRES_SEEPED, BITS_OF_THE_METRES_SEEPED),
            ofAStep(packed.x, 2 * BITS_OF_THE_METRES_SEEPED, BITS_OF_THE_METRES_SEEPED));
        float3 root = float3(
            ofAStep(packed.y, 0, BITS_OF_A_BYTE),
            ofAStep(packed.y, BITS_OF_A_BYTE, BITS_OF_A_BYTE),
            ofAStep(packed.y, 2 * BITS_OF_A_BYTE, BITS_OF_A_BYTE));
        Seeping seeping;

        seeping.metres = FEWEST_METRES_SEEPED * exp2(doublings * DOUBLINGS_OF_THE_METRES_SEEPED);
        seeping.forward = (ofAStep(packed.x, 3 * BITS_OF_THE_METRES_SEEPED, BITS_OF_HOW_FORWARD_IT_SEEPS)
            * ((1 << BITS_OF_HOW_FORWARD_IT_SEEPS) - 1) - (1 << (BITS_OF_HOW_FORWARD_IT_SEEPS - 1)))
            / float((1 << (BITS_OF_HOW_FORWARD_IT_SEEPS - 1)) - 1) * MOST_FORWARD_IT_SEEPS;
        seeping.givesBack = root * root;
        seeping.share = ofAStep(packed.y, SHARE_THAT_SEEPS_FROM, BITS_OF_THE_SHARE_THAT_SEEPS);
        seeping.isFromBehind = (packed.y & SEEPS_FROM_BEHIND) != 0;

        return seeping;
    }

    public static uint2 givingBack(uint2 packed, float3 givesBack)
    {
        return max(givesBack.r, max(givesBack.g, givesBack.b)) > 0.0
            ? uint2(packed.x, packed.y & ~ROOTS_OF_WHAT_IS_GIVEN_BACK | rootsOf(givesBack))
            : uint2(0);
    }

    static uint rootsOf(float3 givesBack)
    {
        float3 root = sqrt(saturate(givesBack));

        return toAStep(root.r, 0, BITS_OF_A_BYTE)
            | toAStep(root.g, BITS_OF_A_BYTE, BITS_OF_A_BYTE)
            | toAStep(root.b, 2 * BITS_OF_A_BYTE, BITS_OF_A_BYTE);
    }

    public uint2 packed()
    {
        uint shared = toAStep(share, SHARE_THAT_SEEPS_FROM, BITS_OF_THE_SHARE_THAT_SEEPS);

        if (shared == 0 || !(max(givesBack.r, max(givesBack.g, givesBack.b)) > 0.0))
        {
            return 0;
        }

        float3 doublings = log2(max(metres, FEWEST_METRES_SEEPED) / FEWEST_METRES_SEEPED)
            / DOUBLINGS_OF_THE_METRES_SEEPED;
        float middling = float(1 << (BITS_OF_HOW_FORWARD_IT_SEEPS - 1));
        float turned = clamp(forward / MOST_FORWARD_IT_SEEPS, -1.0, 1.0) * (middling - 1.0) + middling;

        return uint2(
            toAStep(doublings.r, 0, BITS_OF_THE_METRES_SEEPED)
                | toAStep(doublings.g, BITS_OF_THE_METRES_SEEPED, BITS_OF_THE_METRES_SEEPED)
                | toAStep(doublings.b, 2 * BITS_OF_THE_METRES_SEEPED, BITS_OF_THE_METRES_SEEPED)
                | (uint(round(turned)) << (3 * BITS_OF_THE_METRES_SEEPED)),
            rootsOf(givesBack)
                | shared
                | (isFromBehind ? SEEPS_FROM_BEHIND : 0));
    }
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

public struct Stream
{
    public uint first;
    public uint tints;
    public uint sets;

    public static Stream at(uint beside)
    {
        uint what = heap[beside];
        Stream stream;

        stream.first = beside + 1;
        stream.tints = (what & IS_TINTED) != 0 ? WORDS_OF_A_TINT : 0;
        stream.sets = what >> 1;

        return stream;
    }

    public uint of(uint corner)
    {
        return first + corner * (tints + sets * WORDS_OF_A_SPOT);
    }

    public float4 tint(uint corner)
    {
        uint at = of(corner);
        uint2 words = uint2(heap[at], heap[at + 1]);

        return float4(words.x & 0xffff, words.x >> 16, words.y & 0xffff, words.y >> 16) / 65535.0;
    }

    public float2 spot(uint corner, uint set)
    {
        uint at = of(corner) + tints + (set - 1) * WORDS_OF_A_SPOT;

        return float2(asfloat(heap[at]), asfloat(heap[at + 1]));
    }
};

public struct Read
{
    public float2 at;
    public Reach reach;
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
    public uint3 corners;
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
        laying.corners = 0;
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
        return Laying.among(instance, cornersOf(instance, triangle), between, at, reach);
    }

    public static Laying among(
        Instance instance,
        uint3 corners,
        float2 between,
        float2 at,
        Reach reach)
    {
        Laying laying = Laying.alone(at, reach);

        laying.beside = instance.beside;
        laying.corners = corners;
        laying.dressedIn = instance.material;
        laying.between = between;

        return laying;
    }

    Read by(Material material, uint use)
    {
        return byTheSet((material.flags >> (SETS_FROM + use * BITS_OF_A_SET)) & ((1 << BITS_OF_A_SET) - 1));
    }

    public Read byTheSet(uint set)
    {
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

        float2 first = stream.spot(corners.x, set);
        float2 right = stream.spot(corners.y, set) - first;
        float2 down = stream.spot(corners.z, set) - first;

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

public bool isSeenThrough(Instance instance)
{
    return materials[instance.material].transmission > 0.0;
}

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
    return instance.beside == NOTHING_BESIDE
        ? material
        : tintedAmong(material, instance, cornersOf(instance, triangle), between);
}

public Material tintedAmong(Material material, Instance instance, uint3 corners, float2 between)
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
    public uint sheen;
    public uint2 seeps;
    public uint2 polish;

    public bool isPolished()
    {
        return anyIsPolished() && polish.y != 0;
    }

    public Polish itsPolish()
    {
        return Polish.of(polish, normal);
    }

    public bool hidesUnderASmootherCoat()
    {
        return isPolished()
            && ofAStep(polish.y, 0, BITS_OF_A_COAT) > 0.0
            && ofAStep(polish.y, ROUGHNESS_OF_A_COAT_FROM, BITS_OF_THE_ROUGHNESS_OF_A_COAT) < roughness;
    }

    public float roughnessOfTheSmoothest()
    {
        return hidesUnderASmootherCoat()
            ? ofAStep(polish.y, ROUGHNESS_OF_A_COAT_FROM, BITS_OF_THE_ROUGHNESS_OF_A_COAT)
            : roughness;
    }

    public uint2 polishBesideTheSmoothest()
    {
        if (!hidesUnderASmootherCoat())
        {
            return polish;
        }

        uint within = ((1u << BITS_OF_THE_ROUGHNESS_OF_A_COAT) - 1) << ROUGHNESS_OF_A_COAT_FROM;
        uint beneath = toAStep(roughness, ROUGHNESS_OF_A_COAT_FROM, BITS_OF_THE_ROUGHNESS_OF_A_COAT);

        return uint2(polish.x, (polish.y & ~within) | beneath | HOLDS_THE_ROUGHNESS_BENEATH);
    }

    [mutating]
    public void isPolishedBeside(uint2 beside, float smoothest)
    {
        roughness = smoothest;
        polish = beside;

        if ((beside.y & HOLDS_THE_ROUGHNESS_BENEATH) != 0)
        {
            uint within = ((1u << BITS_OF_THE_ROUGHNESS_OF_A_COAT) - 1) << ROUGHNESS_OF_A_COAT_FROM;
            uint ofTheCoat = toAStep(smoothest, ROUGHNESS_OF_A_COAT_FROM, BITS_OF_THE_ROUGHNESS_OF_A_COAT);

            roughness = ofAStep(beside.y, ROUGHNESS_OF_A_COAT_FROM, BITS_OF_THE_ROUGHNESS_OF_A_COAT);
            polish.y = (beside.y & ~(within | HOLDS_THE_ROUGHNESS_BENEATH)) | ofTheCoat;
        }
    }

    [mutating]
    public void showsOfItsPolish(float ofTheCoat, float ofTheGrain)
    {
        if (isPolished() && (ofTheCoat < 1.0 || ofTheGrain < 1.0))
        {
            Polish shown = itsPolish();

            shown.coat *= ofTheCoat;
            shown.grain *= ofTheGrain;
            isPolishedAs(shown);
        }
    }

    [mutating]
    public void isDulledTo(float least)
    {
        if (isPolished())
        {
            Polish dull = itsPolish();

            dull.coatRoughness = max(dull.coatRoughness, least);
            dull.grain = 0.0;
            isPolishedAs(dull);
        }
    }

    [mutating]
    void turnsOver()
    {
        if (!isPolished())
        {
            normal = -normal;

            return;
        }

        Polish turned = itsPolish();

        turned.coatNormal = -turned.coatNormal;
        normal = -normal;
        isPolishedAs(turned);
    }

    [mutating]
    public void isPolishedAs(Polish other)
    {
        polish = other.packedAbout(normal);
    }

    public bool letsLightSeep()
    {
        return anySeeps() && any(seeps != 0);
    }

    public float3 colourOfTheSheen()
    {
        float3 root = float3(
            sheen & 0xff,
            (sheen >> BITS_OF_A_BYTE) & 0xff,
            (sheen >> (2 * BITS_OF_A_BYTE)) & 0xff) / STEPS_OF_A_BYTE;

        return root * root;
    }

    public float roughnessOfTheSheen()
    {
        return float(sheen >> (3 * BITS_OF_A_BYTE)) / STEPS_OF_A_BYTE;
    }

    [mutating]
    public void showsOfItsSheen(float share)
    {
        if (sheen != 0 && share < 1.0)
        {
            sheen = packedSheen(colourOfTheSheen() * share, roughnessOfTheSheen());
        }
    }

    [mutating]
    public void showsOfWhatSeeps(float share, float givesBack)
    {
        if (letsLightSeep() && (share < 1.0 || givesBack < 1.0))
        {
            Seeping seeping = Seeping.of(seeps);

            seeping.share *= share;
            seeping.givesBack *= givesBack;
            seeps = seeping.packed();
        }
    }

    [mutating]
    public void partsWithWhatSeeps(float width)
    {
        if (!letsLightSeep())
        {
            return;
        }

        Seeping seeping = Seeping.of(seeps);
        float farthest = seeping.farthest();

        seeping.share *= smoothstep(
            WIDTHS_SEEPED_UNSEEN,
            WIDTHS_SEEPED_WHOLLY_SEEN,
            farthest / max(width, FEWEST_METRES_SEEPED));
        seeps = seeping.packed();

        if (any(seeps != 0))
        {
            seeping = Seeping.of(seeps);
            diffuse = max(diffuse - seeping.gives(), 0.0);
        }
    }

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

    [mutating]
    public void isFoamed(float covered)
    {
        float hides = min(covered * (within ? FOAM_HIDES_FROM_BENEATH : 1.0), FOAM_HIDES_AT_MOST);
        float letsIn = transmission * (1.0 - hides);

        diffuse = lerp(diffuse * (1.0 - transmission), float3(FOAM_GIVES_BACK), hides)
            / max(1.0 - letsIn, 1e-3);
        transmission = letsIn;
        roughness = lerp(roughness, FOAM_IS_AS_ROUGH_AS, hides);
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

public uint packedSheen(float3 colour, float roughness)
{
    uint4 steps = uint4(round(float4(sqrt(saturate(colour)), saturate(roughness)) * STEPS_OF_A_BYTE));
    uint packed = steps.r
        | (steps.g << BITS_OF_A_BYTE)
        | (steps.b << (2 * BITS_OF_A_BYTE))
        | (steps.a << (3 * BITS_OF_A_BYTE));

    return (packed & BITS_OF_THREE_BYTES) != 0 ? packed : 0;
}

public bool isUncommon(Material material)
{
    return anyIsUncommon() && (material.flags & UNCOMMON) != 0;
}

public Uncommon uncommonOf(Material material)
{
    return reinterpret<Uncommon>(materials[material.ground]);
}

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

public float2 textureAt(Instance instance, uint index)
{
    uint at = instance.corners + index * WORDS_OF_A_CORNER;
    float4 laid = materials[instance.material].laid;

    return float2(asfloat(heap[at + 3]), asfloat(heap[at + 4])) * laid.xy + laid.zw;
}

public uint3 cornersOf(Instance instance, uint triangle)
{
    uint at = instance.indices + triangle * 3;

    return uint3(heap[at], heap[at + 1], heap[at + 2]);
}

public uint3 cornersSeen(Instance instance, uint triangle)
{
    return isOfACluster(triangle)
        ? cornersOfATriangle(heap, instance.clusters, triangle)
        : cornersOf(instance, triangle);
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
    corner.at = textureAt(instance, index);

    return corner;
}

public Triangle triangleOf(Instance instance, uint triangle)
{
    return triangleAmong(instance, cornersOf(instance, triangle));
}

public Triangle triangleAmong(Instance instance, uint3 corners)
{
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

public float4 sampled(uint texture, Read read)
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
    float open;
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

public float2 finishIn(Material material, float4 held)
{
    return (material.flags & ROUGHNESS_IN_GREEN) != 0 ? held.gb : held.rg;
}

float openToTheLight(Material material, Laying laying)
{
    if (material.occlusionTexture == NO_TEXTURE)
    {
        return 1.0;
    }

    float open = sampled(material.occlusionTexture, laying.at, laying.reach).r;

    return saturate(lerp(1.0, open, material.occlusion));
}

uint2 seepingOf(Material material, Laying laying, float3 givesBack)
{
    if (!anySeeps() || !isUncommon(material))
    {
        return 0;
    }

    Uncommon uncommon = uncommonOf(material);
    Seeping seeping;

    seeping.metres = uncommon.metresSeeped;
    seeping.share = uncommon.shareThatSeeps;
    seeping.forward = uncommon.seepsForward;
    seeping.givesBack = givesBack;
    seeping.isFromBehind = false;

    if (seeping.share <= 0.0)
    {
        return 0;
    }

    if (uncommon.metresSeepedTexture != NO_TEXTURE)
    {
        seeping.metres *= sampled(
            uncommon.metresSeepedTexture,
            laying.byTheSet(uncommon.setOfTheMetresSeeped())).rgb;
    }

    if (uncommon.shareThatSeepsTexture != NO_TEXTURE)
    {
        seeping.share *= sampled(
            uncommon.shareThatSeepsTexture,
            laying.byTheSet(uncommon.setOfTheShareThatSeeps())).a;
    }

    if (uncommon.seepsForwardTexture != NO_TEXTURE)
    {
        seeping.forward *= sampled(
            uncommon.seepsForwardTexture,
            laying.byTheSet(uncommon.setOfHowForwardItSeeps())).r;
    }

    return seeping.packed();
}

uint sheenOf(Material material, Laying laying, float open)
{
    if (!anyHasASheen() || !isUncommon(material))
    {
        return 0;
    }

    Uncommon uncommon = uncommonOf(material);
    float3 colour = uncommon.sheen;
    float roughness = uncommon.sheenRoughness;

    if (uncommon.sheenTexture != NO_TEXTURE)
    {
        colour *= sampled(uncommon.sheenTexture, laying.byTheSet(uncommon.setOfTheSheen())).rgb;
    }

    if (uncommon.sheenRoughnessTexture != NO_TEXTURE)
    {
        roughness *= sampled(
            uncommon.sheenRoughnessTexture,
            laying.byTheSet(uncommon.setOfItsRoughness())).a;
    }

    return packedSheen(working(colour, material.flags) * open, roughness);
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

    float open = openToTheLight(material, laying);

    looks.diffuse = saturate(working(looks.diffuse, material.flags)) * open;
    looks.specular = saturate(working(looks.specular, material.flags)) * open;
    looks.roughness = saturate(looks.roughness);
    looks.open = open;

    return looks;
}

public float3 leanedBy(Material material, Read read)
{
    return leanedBy(material.reliefTexture, material.relief, read);
}

float3 leanedBy(uint relief, float times, Read read)
{
    float2 slope = (sampled(relief, read).rg * 2.0 - 1.0) * times;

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
        laid.looks.open = 1.0;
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

float metresAcross(Reach reach)
{
    return max(radiansAcross(float2(1.0, 0.0), reach), radiansAcross(float2(0.0, 1.0), reach));
}

Waving wavesAt(float2 place, Reach reach, float strength, float deep)
{
    Waving waving;
    float2 carried = 0.0;

    waving.slope = 0.0;
    waving.unseen = 0.0;

    float ruffled = lerp(1.0, ruffledAt(place + frame.rufflesAside), frame.gusty);

    for (uint longest = 0; longest < MOST_WAVES; longest++)
    {
        float4 wave = frame.waves[longest];
        float leans = wave.w * strength;

        if (leans <= 0.0)
        {
            continue;
        }

        float aMetre = length(wave.xy);

        leans *= openAt(aMetre, deep) * leansWhereRuffled(ruffled, 2.0 * PI / aMetre);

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

struct RingsSeen
{
    float2 slope;
    float foam;
};

uint shoreUnder(uint shore, float2 fromTheMiddle)
{
    if (heap[shore] != IS_IN_TILES)
    {
        return shore;
    }

    Tiles tiles = Tiles(heap[shore + 1], heap[shore + 2], heap[shore + 3], heap[shore + 4], heap[shore + 5]);
    uint lies = tiles.reach(fromTheMiddle)
        ? heap[shore + WORDS_BEFORE_THE_TILES + tiles.under(fromTheMiddle)]
        : NO_TILE;

    return lies == NO_TILE ? NO_SHORE : shore + lies;
}

Shored shoredAt(uint coast, float2 fromTheMiddle)
{
    uint shore = shoreUnder(coast, fromTheMiddle);

    if (shore == NO_SHORE)
    {
        return Shored.open();
    }

    Along along = Along(
        Shoreline.read(
            heap[shore],
            heap[shore + 1],
            heap[shore + 2],
            heap[shore + 3],
            heap[shore + 4]),
        fromTheMiddle);
    Shored shored = {};

    for (uint one = 0; one < 4; one++)
    {
        uint at = shore + WORDS_OF_A_SHORE + along.at[one] * WORDS_SHORED;

        shored.adds(uint3(heap[at], heap[at + 1], heap[at + 2]), along.weighs[one]);
    }

    return shored;
}

struct Sea
{
    float2 slope;
    float unseen;
    float foam;
};

struct Running
{
    Sea sea;
    float2 foamLies;
};

Sea seaAt(Instance instance, float2 place, Reach reach, Material material)
{
    Sea sea;

    if (material.ground == NO_SHORE)
    {
        Waving open = wavesAt(place, reach, material.relief, EVERYWHERE_DEEP);

        sea.slope = open.slope;
        sea.unseen = open.unseen;
        sea.foam = 0.0;

        return sea;
    }

    float2 fromTheMiddle = place - float2(instance.worldFromGrid[0].w, instance.worldFromGrid[2].w);
    Shored shored = shoredAt(material.ground, fromTheMiddle);
    Waving waving = wavesAt(place, reach, material.relief, shored.deep);
    Blowing blowing;

    blowing.windward = frame.windward;
    blowing.gusts = frame.gusts;
    blowing.strength = material.relief;

    Surged surged = surgedAt(
        frame.rollers,
        blowing,
        shored,
        fromTheMiddle,
        0.0,
        metresAcross(reach));

    sea.slope = waving.slope + surged.slope;
    sea.unseen = waving.unseen;
    sea.foam = surged.foam;

    return sea;
}

static const uint IS_WHITENED = 1u << 31;
static const uint WORDS_OF_A_REACH = 6;

float whiteAt(uint reach, float2 at)
{
    float2 from = float2(asfloat(heap[reach + 1]), asfloat(heap[reach + 2]));
    uint2 many = uint2(heap[reach + 4], heap[reach + 5]);
    float2 on = clamp((at - from) / asfloat(heap[reach + 3]), float2(0.0), float2(many - 1));
    uint2 first = min(uint2(on), many - 2);
    float2 share = on - float2(first);
    float whites[4];

    for (uint one = 0; one < 4; one++)
    {
        uint place = (first.y + (one >> 1)) * many.x + first.x + (one & 1);

        whites[one] = float((heap[reach + WORDS_OF_A_REACH + place / 4] >> (place % 4 * 8)) & 0xff);
    }

    return lerp(lerp(whites[0], whites[1], share.x), lerp(whites[2], whites[3], share.x), share.y)
        / 255.0;
}

Running runningAt(Reached reached, Reach reach, Material material)
{
    Running running;
    float3 aside = normalize(reached.tangent);
    float3 onward = cross(reached.normal, aside) * reached.handed;
    float upright = max(abs(reached.normal.y), 1e-3);
    float falls = sqrt(max(1.0 - upright * upright, 0.0)) / upright;
    bool isByLevel = reach.level >= 0.0;
    bool isWhitened = (material.ground & IS_WHITENED) != 0;
    uint lies = material.ground & ~IS_WHITENED;

    Ran ran = ranTo(
        reached.at,
        isByLevel ? float2(reach.level, 0.0) : reach.over,
        isByLevel ? float2(0.0, reach.level) : reach.under,
        falls,
        isWhitened ? heap[lies] : lies,
        frame.partOfTheRound,
        material.relief);

    running.sea.slope = aside.xz * ran.leans.x + onward.xz * ran.leans.y;
    running.sea.unseen = ran.unseen;
    running.sea.foam = isWhitened
        ? max(ran.foam, whiteAt(lies, reached.at) * ran.patch)
        : ran.foam;
    running.foamLies = ran.carried;

    return running;
}

static const float CELLS_A_RING_IS_LOST_OVER = 4.0;

RingsSeen ringsSeenAt(float2 place, Reach reach)
{
    RingsSeen seen;

    seen.slope = 0.0;
    seen.foam = 0.0;

    if (frame.rings == NO_RINGS || stirredAt(place) <= 0.0)
    {
        return seen;
    }

    float over = metresAcross(reach) / METRES_OF_A_RING;
    float held = exp(-over * over / (CELLS_A_RING_IS_LOST_OVER * CELLS_A_RING_IS_LOST_OVER));
    RingsAbout about = ringsAbout(frame.ringsCell, frame.ringsAside, place);

    for (uint one = 0; one < 4; one++)
    {
        uint at = frame.rings + about.at[one] * WORDS_OF_A_RING;

        seen.foam += about.weighs[one] * unpackHalf2x16ToFloat(heap[at]).y;
        seen.slope += about.weighs[one] * unpackHalf2x16ToFloat(heap[at + 1]);
    }

    seen.slope *= about.there * held;
    seen.foam *= about.there;

    return seen;
}

float2 whereFoamLies(float2 fromTheEye)
{
    return fromTheEye + frame.ringsAside + float2(frame.ringsCell) * METRES_OF_A_RING;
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

public float3 normalOf(Reached reached, Material material, Laying laying)
{
    if (material.reliefTexture == NO_TEXTURE || dot(reached.tangent, reached.tangent) <= 0.0)
    {
        return reached.normal;
    }

    float3 leaned = leanedBy(material, laying.by(material, SET_OF_THE_RELIEF));
    float3 tangent = normalize(reached.tangent);
    float3 other = cross(reached.normal, tangent) * reached.handed;

    return normalize(tangent * leaned.x + other * leaned.y + reached.normal * leaned.z);
}

public float3 leanedTo(float3 leaned, float3 normal)
{
    float bent = dot(leaned, leaned);

    if (!isfinite(bent) || bent < 1e-12)
    {
        return normal;
    }

    return abs(bent - 1.0) < AS_GOOD_AS_ONE ? leaned : leaned / sqrt(bent);
}

uint2 polishOf(Reached reached, Material material, Laying laying, float3 normal, float open)
{
    if (!anyIsPolished() || !isUncommon(material))
    {
        return 0;
    }

    Uncommon uncommon = uncommonOf(material);
    Polish polish = Polish.none(reached.normal);

    polish.coat = uncommon.coat * open;
    polish.coatRoughness = uncommon.coatRoughness;
    polish.grain = uncommon.grain;

    if (polish.coat <= 0.0 && polish.grain <= 0.0)
    {
        return 0;
    }

    if (uncommon.coatTexture != NO_TEXTURE)
    {
        polish.coat *= sampled(uncommon.coatTexture, laying.byTheSet(uncommon.setOfTheCoat())).r;
    }

    if (uncommon.coatRoughnessTexture != NO_TEXTURE)
    {
        polish.coatRoughness *= sampled(
            uncommon.coatRoughnessTexture,
            laying.byTheSet(uncommon.setOfTheRoughnessOfTheCoat())).g;
    }

    if (dot(reached.tangent, reached.tangent) <= 0.0)
    {
        return polish.packedAbout(normal);
    }

    float3 tangent = normalize(reached.tangent);
    float3 other = cross(reached.normal, tangent) * reached.handed;

    if (uncommon.coatReliefTexture != NO_TEXTURE)
    {
        float3 leaned = leanedBy(
            uncommon.coatReliefTexture,
            uncommon.coatRelief,
            laying.byTheSet(uncommon.setOfTheReliefOfTheCoat()));

        polish.coatNormal = tangent * leaned.x + other * leaned.y + reached.normal * leaned.z;
    }

    float2 way = float2(1.0, 0.0);

    if (uncommon.grainTexture != NO_TEXTURE)
    {
        float3 held = sampled(uncommon.grainTexture, laying.byTheSet(uncommon.setOfTheGrain())).rgb;

        way = held.rg * 2.0 - 1.0;
        polish.grain *= held.b;
    }

    float2 turned = uncommon.grainTurned;

    way = float2(way.x * turned.x - way.y * turned.y, way.x * turned.y + way.y * turned.x);
    polish.along = normalize(tangent * way.x + other * way.y + reached.normal * 1e-4);

    return polish.packedAbout(normal);
}

public float3 leaningToward(float3 normal, float3 toward)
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
    surface.sheen = 0;
    surface.seeps = 0;
    surface.polish = 0;

    float foam = 0.0;
    float2 foamLies = whereFoamLies(reached.place.xz);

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
            Sea sea;

            if ((material.flags & RUNS) != 0)
            {
                Running running = runningAt(reached, laying.reach, material);

                sea = running.sea;
                foamLies = running.foamLies;
            }
            else
            {
                sea = seaAt(instance, reached.place.xz, laying.reach, material);
            }

            RingsSeen rings = ringsSeenAt(reached.place.xz, laying.reach);
            float2 slope = sea.slope + rings.slope;
            float3 leaned = float3(-slope.x, 0.0, -slope.y);

            surface.normal = normalize(reached.normal + (reached.normal.y < 0.0 ? -leaned : leaned));
            looks.roughness = roughenedBy(looks.roughness, sea.unseen);
            foam = max(rings.foam, sea.foam);
        }
        else
        {
            surface.normal = normalOf(reached, material, laying);
        }

        surface.sheen = sheenOf(material, laying, looks.open);
        surface.seeps = seepingOf(material, laying, looks.diffuse);
        surface.polish = polishOf(reached, material, laying, surface.normal, looks.open);
        worksOut(instance, reached, laying, material, looks, surface);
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
        surface.turnsOver();
        surface.within = surface.solid;
        bulge = reached.bulgeUnder;

        if (surface.letsLightSeep())
        {
            surface.seeps.y |= SEEPS_FROM_BEHIND;
        }
    }

    surface.bulge = surface.waved ? 0.0 : max(dot(bulge, surface.facing), 0.0);
    surface.strays = 0.0;

    float3 smooth = (material.flags & GROUND) != 0
        ? surface.normal
        : dot(reached.normal, surface.normal) < 0.0 ? -reached.normal : reached.normal;

    bared.smooth = packSnorm2x16(folded(smooth));
    bared.metalness = looks.metalness;
    bared.reflects = material.reflects;
    baresWhatWorkedOut(material, bared);

    if (surface.waved)
    {
        surface.isFoamed(coveredByFoam(
            foamLies,
            foam,
            metresAcross(laying.reach)));
        surface.normal = mirroringWhatIsAbove(surface.normal, surface.facing, toward);
    }

    surface.normal = leaningToward(surface.normal, toward);

    return surface;
}
