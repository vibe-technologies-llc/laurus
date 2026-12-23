module aperture;

public static const float A_WHOLE_TURN = 6.283185307179586;
static const float MOST_TAPS_ALONG_A_RADIUS = 8.0;
static const float SHARES_OF_WHAT_IS_BEFORE_FROM = 0.75;
static const float SHARES_OF_WHAT_IS_BEFORE_UP_TO = 1.5;
static const uint LEAST_BLADES = 3;

public static const uint HALF_PIXELS_OF_A_TILE = 8;

public struct Aperture
{
    public float widest;
    public float blurs;
    public float perMetreInFocus;
    public uint blades;
};

public float blurredBy(Aperture aperture, float away)
{
    float perMetre = away > 0.0 ? 1.0 / away : 0.0;

    return clamp(
        aperture.blurs * (aperture.perMetreInFocus - perMetre),
        -aperture.widest,
        aperture.widest);
}

public float rimToward(Aperture aperture, float2 aside)
{
    if (aperture.blades < LEAST_BLADES)
    {
        return 1.0;
    }

    float between = A_WHOLE_TURN / float(aperture.blades);
    float turned = atan2(aside.x, -aside.y);
    float off = turned - between * floor(turned / between) - between * 0.5;

    return cos(between * 0.5) / cos(off);
}

public float shareOfARound(Aperture aperture)
{
    float between = A_WHOLE_TURN / float(max(aperture.blades, LEAST_BLADES));

    return aperture.blades < LEAST_BLADES ? 1.0 : sin(between) / between;
}

public int apartOver(float radius)
{
    return int(ceil(radius / MOST_TAPS_ALONG_A_RADIUS)) | 1;
}

public int apartBehind(Aperture aperture)
{
    return apartOver(blurredBy(aperture, 0.0) * 0.5);
}

public float isBefore(float blur)
{
    return smoothstep(SHARES_OF_WHAT_IS_BEFORE_FROM, SHARES_OF_WHAT_IS_BEFORE_UP_TO, -blur);
}
