module beside;

import shared.buffered;
import shared.shape;
import shared.viewed;

static const float AS_ROUGH = 0.1;
static const float FACING_ALIKE = 16.0;
static const float HEED_OF_ANOTHER_SURFACE = 0.02;
public static const float LEAST_LIGHT = 1e-6;
static const float MOST_HEARD_OF_ANOTHER_SURFACE = 4.0;
static const float PIXELS_OFF_ITS_PLANE = 1.0;

public struct Heard
{
    public float4 cameAndKept;
    public float share;
};

public struct Beside
{
    public float3 place;
    public float3 plane;
    public float roughness;
    public float within;
    public bool isThere;

    public static Beside at(int2 pixel, float pixelsApart)
    {
        float far = away[pixel];
        Beside beside;

        beside.place = throughPixel(float2(pixel) + 0.5 - frame.jitter) * far;
        beside.plane = unfolded(facing[pixel].zw);
        beside.roughness = specular[pixel].a;
        beside.within = frame.angleOfAPixel * far * pixelsApart * PIXELS_OFF_ITS_PLANE;
        beside.isThere = far > 0.0;

        return beside;
    }

    public float isOneWith(int2 other)
    {
        float far = away[other];

        if (far <= 0.0 || abs(specular[other].a - roughness) > AS_ROUGH)
        {
            return 0.0;
        }

        float3 there = throughPixel(float2(other) + 0.5 - frame.jitter) * far;
        float off = dot(there - place, plane) / within;
        float alike = saturate(dot(unfolded(facing[other].zw), plane));

        return pow(alike, FACING_ALIKE) * exp(-off * off);
    }

    public Heard hears(int2 other, float4 cameAndKept, float2 ownKept)
    {
        Heard heard;

        heard.share = 0.0;
        heard.cameAndKept = 0.0;

        if (away[other] <= 0.0)
        {
            return heard;
        }

        float isOne = isOneWith(other);
        float isAnother = HEED_OF_ANOTHER_SURFACE * (1.0 - isOne);
        float2 asDim = min(ownKept, cameAndKept.zw);
        float2 owed = clamp(cameAndKept.xy / max(cameAndKept.zw, LEAST_LIGHT), 0.0, MOST_HEARD_OF_ANOTHER_SURFACE);

        heard.share = isOne + isAnother;
        heard.cameAndKept = cameAndKept * isOne + float4(asDim * owed, asDim) * isAnother;

        return heard;
    }
};

public int2 standsFor(int2 block)
{
    return min(block * 2, int2(frame.size) - 1);
}
