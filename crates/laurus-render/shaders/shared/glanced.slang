module glanced;

import shared.buffered;
import shared.chance;
import shared.scattering;
import shared.shape;
import shared.skied;
import shared.viewed;
import shared.world;

public static const float ROUGHEST_GLANCED = 0.7;

static const uint STEPS = 32;
static const uint HALVINGS = 5;
static const uint TAPS = 4;
static const float PIXELS_A_STEP = 3.0;
static const float CROWDED_TOWARD_THE_START = 1.6;
static const float SMOOTHEST_FADED = 0.45;
static const float SHARE_OF_THE_LOBE_ASKED = 0.75;
static const float SHARE_FADED_AT_THE_EDGE = 0.08;
static const float METRES_GLANCED = 400.0;
static const float NEAREST = 0.05;
static const float LIFTED_BY = 0.003;
static const float NEARER_BY = 0.001;
static const float THICK_BY = 0.03;
static const float LEAST_THICK = 0.08;
static const float MOST_PIXELS_BLURRED = 24.0;
static const float GOLDEN_TURN = 2.39996323;

public struct Glanced
{
    public float3 light;
    public float share;

    static Glanced nothing()
    {
        Glanced glanced;

        glanced.light = 0.0;
        glanced.share = 0.0;

        return glanced;
    }
};

struct Path
{
    float3 from;
    float3 to;

    static Path along(float3 place, float3 toward, float metres)
    {
        Path path;

        path.from = onTheScreen(place);
        path.to = onTheScreen(place + toward * metres);

        return path;
    }

    float3 at(float part)
    {
        return lerp(from, to, part);
    }

    float leavesAt()
    {
        float2 size = float2(frame.size);
        float2 way = to.xy - from.xy;
        float2 left = select(way > 0.0, (size - 0.5 - from.xy) / max(way, 1e-4), (0.5 - from.xy) / min(way, -1e-4));

        return saturate(min(left.x, left.y));
    }
};

float shareInTheMiddle(float2 at)
{
    float2 aside = min(at, float2(frame.size) - at) / float2(frame.size);

    return saturate(min(aside.x, aside.y) / SHARE_FADED_AT_THE_EDGE);
}

float3 lightAbout(Texture2D<float4> lit, float2 at, float ahead, float blurred, float turned)
{
    int2 last = int2(frame.size) - 1;
    float3 sum = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < TAPS; tap++)
    {
        float around = GOLDEN_TURN * float(tap) + turned;
        float out = blurred * sqrt((float(tap) + 0.5) / float(TAPS));
        int2 pixel = clamp(int2(at + out * float2(cos(around), sin(around))), int2(0), last);
        float far = away[pixel];
        float weight = far > 0.0 && abs(far - ahead) < 0.1 * ahead ? 1.0 : 1e-3;

        sum += lit[pixel].rgb * weight;
        together += weight;
    }

    return sum / together;
}

public Glanced glancedFrom(Surface surface, Lobes lobes, Texture2D<float4> lit, inout Chance chance)
{
    float2 two = chance.two();
    float3 between = facetOf(lobes, float2(two.x, two.y * SHARE_OF_THE_LOBE_ASKED));
    float3 toward = reflect(-lobes.from, between);

    if (dot(toward, surface.facing) <= 0.0)
    {
        toward = reflect(-lobes.from, lobes.normal);
    }

    float ahead = dot(surface.place, frame.forward);
    float climbs = dot(toward, frame.forward);
    float metres = climbs < 0.0 ? min((ahead - NEAREST) / -climbs, METRES_GLANCED) : METRES_GLANCED;

    if (metres <= 0.0)
    {
        return Glanced.nothing();
    }

    float3 lifted = surface.place + surface.facing * (surface.strays + ahead * LIFTED_BY);
    Path path = Path.along(lifted, toward, metres);
    float leaves = path.leavesAt();
    float pixels = length((path.to.xy - path.from.xy) * leaves);
    uint steps = uint(clamp(pixels / PIXELS_A_STEP, 1.0, float(STEPS)));
    float offset = chance.one();
    float before = 0.0;
    float beforeAhead = ahead;

    for (uint step = 0; step < steps; step++)
    {
        float part = leaves * pow((float(step) + offset) / float(steps), CROWDED_TOWARD_THE_START);
        float3 at = path.at(part);
        float here = 1.0 / at.z;
        float seen = away[uint2(at.xy)];
        float thick = max(LEAST_THICK + here * THICK_BY, 1.5 * abs(here - beforeAhead));

        if (seen > 0.0 && here > seen * (1.0 + NEARER_BY) && here < seen + thick)
        {
            float near = before;
            float past = part;

            for (uint halving = 0; halving < HALVINGS; halving++)
            {
                float middle = (near + past) * 0.5;
                float3 tried = path.at(middle);
                float found = away[uint2(tried.xy)];

                if (found > 0.0 && 1.0 / tried.z > found * (1.0 + NEARER_BY))
                {
                    past = middle;
                }
                else
                {
                    near = middle;
                }
            }

            float3 met = path.at(past);
            float reached = away[uint2(met.xy)];
            float ofTheRay = 1.0 / met.z;

            if (reached > 0.0 && ofTheRay < reached + LEAST_THICK + reached * THICK_BY)
            {
                if (dot(unfolded(facing[uint2(met.xy)].zw), toward) > 0.0)
                {
                    return Glanced.nothing();
                }

                float3 struck = throughPixel(met.xy - frame.jitter) * reached;
                float spread = lobes.alpha * 0.5 * length(struck - surface.place)
                    / (reached * frame.angleOfAPixel);
                Glanced glanced;

                glanced.light = lightAbout(
                    lit,
                    met.xy,
                    reached,
                    min(spread, MOST_PIXELS_BLURRED),
                    chance.one() * 2.0 * PI);
                glanced.share = shareInTheMiddle(met.xy)
                    * smoothstep(ROUGHEST_GLANCED, SMOOTHEST_FADED, surface.roughness);

                return glanced;
            }
        }

        before = part;
        beforeAhead = here;
    }

    float3 last = path.at(leaves);

    if (leaves >= 1.0 && climbs > 0.0 && away[uint2(last.xy)] <= 0.0)
    {
        Glanced glanced;

        glanced.light = skyMirrored(toward, lobes.alpha);
        glanced.share = shareInTheMiddle(last.xy)
            * smoothstep(ROUGHEST_GLANCED, SMOOTHEST_FADED, surface.roughness);

        return glanced;
    }

    return Glanced.nothing();
}
