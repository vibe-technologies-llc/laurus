import shared.buffered;
import shared.chance;
import shared.filled;
import shared.shape;
import shared.things;
import shared.viewed;
import shared.world;

static const uint STREAM_OF_WHAT_RISES = 33;
static const uint COLOURS = 3;
static const uint TAPS_OF_A_COLOUR = 6;
static const uint TAPS = COLOURS * TAPS_OF_A_COLOUR;
static const float GOLDEN_TURN = 2.39996323;
static const float LEAST_LEFT = 1e-3;

static const float GOLDEN_PART = 0.618033989;
static const uint PIXELS_OF_A_PATCH = 4;
static const uint WAYS_TO_TAP = PIXELS_OF_A_PATCH * PIXELS_OF_A_PATCH;

[[vk::binding(20, 0)]] RWTexture2D<float4> risen;
[[vk::binding(23, 0)]] Texture2D<float4> sunk;

struct Spreading
{
    float3 narrowed;

    static Spreading of(Seeping seeping)
    {
        float3 back = seeping.givesBack;
        float3 aside = back - 0.8;
        Spreading spreading;

        spreading.narrowed = (1.9 - back + 3.5 * aside * aside) / seeping.metres;

        return spreading;
    }

    float metresWithin(uint colour, float share)
    {
        float left = max(1.0 - share, LEAST_LEFT);
        float grown = 1.0 + 4.0 * left * (2.0 * left + sqrt(1.0 + 4.0 * left * left));
        float root = pow(grown, -1.0 / 3.0);
        float whole = 1.0 + grown * root * root + root;

        return 3.0 / narrowed[colour] * log(whole / (4.0 * left));
    }

    float3 sentTo(float metres)
    {
        float3 far = narrowed * metres;

        return narrowed * (exp(-far) + exp(-far / 3.0));
    }
};

float3 risenAt(uint2 pixel, float far)
{
    Surface surface = surfaceAt(pixel, throughPixel(float2(pixel) + 0.5 - frame.jitter) * far);
    Seeping seeping = Seeping.of(surface.seeps);
    Spreading spreading = Spreading.of(seeping);
    Chance chance = Chance.of(uint2(0), frame.index, STREAM_OF_WHAT_RISES);
    uint2 inThePatch = pixel % PIXELS_OF_A_PATCH;
    uint way = inThePatch.y * PIXELS_OF_A_PATCH + inThePatch.x;
    float turned = 2.0 * PI * frac(chance.one() + float(way) * GOLDEN_PART);
    float moved = frac(chance.one() + (float(way) + 0.5) / float(WAYS_TO_TAP));
    uint instance = instanceSeenAt(pixel);
    float3 first;
    float3 second;
    float3 sum = sunk[pixel].rgb * LEAST_LEFT;
    float3 together = LEAST_LEFT;

    across(surface.facing, first, second);

    for (uint tap = 0; tap < TAPS; tap++)
    {
        float share = (float(tap / COLOURS) + frac(moved + float(tap) / float(TAPS))) / float(TAPS_OF_A_COLOUR);
        float out = max(spreading.metresWithin(tap % COLOURS, share), 1e-6);
        float around = turned + GOLDEN_TURN * float(tap);
        float3 place = surface.place + (first * cos(around) + second * sin(around)) * out;

        if (dot(place, frame.forward) <= 0.0)
        {
            continue;
        }

        float2 seenAt = onTheScreen(place).xy;

        if (any(seenAt < 0.0) || any(seenAt >= float2(frame.size)))
        {
            continue;
        }

        uint2 at = uint2(seenAt);

        if (away[at] <= 0.0 || !lightSeepsAt(at) || !isOfOneThing(instance, instanceSeenAt(at)))
        {
            continue;
        }

        float3 there = throughPixel(float2(at) + 0.5 - frame.jitter) * away[at];
        float above = dot(there - surface.place, surface.facing);
        float apart = sqrt(out * out + above * above);
        float3 drawn = spreading.sentTo(out);
        float3 weight = spreading.sentTo(apart) * (out / apart)
            / max((drawn.r + drawn.g + drawn.b) / float(COLOURS), 1e-30);

        sum += sunk[at].rgb * weight;
        together += weight;
    }

    return sum / together;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float far = away[pixel];

    risen[pixel] = far > 0.0 && lightSeepsAt(pixel)
        ? toTheNearestHalf(float4(sound(risenAt(pixel, far), MOST_LIGHT), 1.0))
        : float4(0.0);
}
