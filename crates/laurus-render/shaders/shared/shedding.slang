module shedding;

import shared.shape;
import shared.viewed;
import shared.world;

[vk::constant_id(6)] const bool KNOWS_NO_PATTERN = false;

public static const uint HAS_A_PATTERN = 0x40000000;
static const float STEPS_OF_A_HALF_TURN = 32767.0;
static const uint STEPS_OF_THE_SHORTER_SIDE = 0x7fff;
static const uint IS_WIDER_THAN_TALL = 0x8000;
static const uint COLOURS_IN_FROM = 16;
static const float COSINE_OF_THE_WIDEST_PICTURE = 0.258819045;
static const float LEAST_AHEAD = 1e-4;
static const float LEAST_ASIDE = 1e-4;
public static const float AS_WIDE_AS_A_PIXEL = -1.0;
static const float LEAST_COSINE_SEEN_AT = 0.0625;
static const float LEAST_SINE_SEEN_AT = 1e-3;
static const float WHITE = 0.99999;
static const float SHARE_OF_A_PATTERN_ROUGHLY = 1.0 / 64.0;
static const float LEAST_HEEDED_OF_A_PATTERN = 0.02;

public struct Catching
{
    public float3 place;
    public float3 facing;
    public float wide;

    public static Catching onAPixel(float3 place, float3 facing)
    {
        return onASpot(place, facing, AS_WIDE_AS_A_PIXEL);
    }

    public static Catching onASpot(float3 place, float3 facing, float wide)
    {
        Catching catching;

        catching.place = place;
        catching.facing = facing;
        catching.wide = wide;

        return catching;
    }

    public static Catching inTheAir(float3 place, float wide)
    {
        return onASpot(place, 0.0, wide);
    }

    float2x3 spanned(float3 from)
    {
        float3 normal = any(facing != 0.0) ? facing : normalize(place - from);
        float3 first;
        float3 second;

        across(normal, first, second);

        if (wide >= 0.0)
        {
            return float2x3(first * wide, second * wide);
        }

        float3 along = normalize(place);
        float3 side = cross(normal, along);
        float sine = length(side);
        float pixel = frame.angleOfAPixel * length(place);

        side = sine > LEAST_SINE_SEEN_AT ? side / sine : first;

        return float2x3(
            side * pixel,
            cross(normal, side) * (pixel / max(abs(dot(normal, along)), LEAST_COSINE_SEEN_AT)));
    }
};

public struct Lamp
{
    public float3 position;
    public float radius;
    public float3 candela;
    public float cosineOfTheEdge;
    public float3 toward;
    public float sharpness;
    public float along;
    public float across;
    public float spanned;
    public uint glows;
    public uint rightward;
    public uint picture;
    public uint profile;
    public uint laid;

    public float3 facesAlong(float3 toTheLamp)
    {
        return spanned * 2.0 > radius * radius ? toward : toTheLamp;
    }

    public float rootOfWhatIsSentToward(float3 toTheLamp)
    {
        return rootsOfWhatIsSentAt(float4(dot(-toTheLamp, toward))).x;
    }

    public float4 rootsOfWhatIsSentAt(float4 cosines)
    {
        if (glows != 0)
        {
            return sqrt(sqrt(lerp(float4(across), float4(along), cosines * cosines)));
        }

        return saturate((cosines - cosineOfTheEdge) * sharpness);
    }

    public bool hasAPattern()
    {
        return !KNOWS_NO_PATTERN && (picture & profile) != NO_TEXTURE;
    }

    public float3 patternOn(Catching catching)
    {
        float3 right = unfoldedFrom(rightward);
        float3 up = cross(right, toward);
        float3x3 turned = float3x3(right, up, toward);
        float3 between = mul(turned, catching.place - position);
        float2x3 spanned = catching.spanned(position);
        float3 over = mul(turned, spanned[0]);
        float3 under = mul(turned, spanned[1]);
        float3 passed = 1.0;

        if (picture != NO_TEXTURE)
        {
            passed = throughThePicture(onThePicture(between, over, under));
        }

        if (profile != NO_TEXTURE)
        {
            passed *= sampled(profile, inTheProfile(between, over, under)).r;
        }

        return passed;
    }

    public float roughlySentTo(float3 place)
    {
        float wide = length(place - position) * widthOfThePattern() * SHARE_OF_A_PATTERN_ROUGHLY;
        float3 light = patternOn(Catching.inTheAir(place, wide));

        return max(max(light.r, max(light.g, light.b)), LEAST_HEEDED_OF_A_PATTERN);
    }

    float widthOfThePattern()
    {
        return picture != NO_TEXTURE ? 2.0 * tangentOfThePicture() : PI;
    }

    float tangentOfThePicture()
    {
        float cosine = max(cosineOfTheEdge, COSINE_OF_THE_WIDEST_PICTURE);

        return sqrt(max(1.0 - cosine * cosine, 1e-8)) / cosine;
    }

    float3 throughThePicture(Read read)
    {
        float4 held = sampled(picture, read);

        if (all(held >= WHITE))
        {
            return 1.0;
        }

        return max(working(held.rgb, laid >> COLOURS_IN_FROM), 0.0) * held.a;
    }

    Read onThePicture(float3 between, float3 over, float3 under)
    {
        float shorter = float(laid & STEPS_OF_THE_SHORTER_SIDE) / float(STEPS_OF_THE_SHORTER_SIDE);
        float2 shown = (laid & IS_WIDER_THAN_TALL) != 0 ? float2(shorter, 1.0) : float2(1.0, shorter);
        float2 scaled = float2(0.5, -0.5) / tangentOfThePicture() * shown;
        float ahead = max(between.z, LEAST_AHEAD);
        float2 aside = between.xy / ahead;
        Read read;

        read.at = 0.5 + aside * scaled;
        read.reach.over = (over.xy - aside * over.z) / ahead * scaled;
        read.reach.under = (under.xy - aside * under.z) / ahead * scaled;
        read.reach.level = -1.0;

        return read;
    }

    Read inTheProfile(float3 between, float3 over, float3 under)
    {
        float squared = max(dot(between, between), 1e-12);
        float aside = max(length(between.xy), sqrt(squared) * LEAST_ASIDE);
        Read read;

        read.at = float2(atan2(between.y, between.x) / (2.0 * PI), atan2(aside, between.z) / PI);
        read.reach.over = turnedInTheProfile(between, over, aside, squared);
        read.reach.under = turnedInTheProfile(between, under, aside, squared);
        read.reach.level = -1.0;

        return read;
    }

    static float2 turnedInTheProfile(float3 between, float3 by, float aside, float squared)
    {
        float around = (between.x * by.y - between.y * by.x) / (aside * aside);
        float down = (between.z * dot(between.xy, by.xy) / aside - aside * by.z) / squared;

        return float2(around / (2.0 * PI), down / PI);
    }
};

[[vk::binding(7, 0)]] public StructuredBuffer<Lamp> lamps;

public bool isOfAPattern(uint light)
{
    return !KNOWS_NO_PATTERN && (light & HAS_A_PATTERN) != 0;
}

public float3 unfoldedFrom(uint words)
{
    return unfolded(max(
        float2(float(int(words << 16) >> 16), float(int(words) >> 16)) / STEPS_OF_A_HALF_TURN,
        -1.0));
}
