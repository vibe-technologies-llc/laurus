module pictured;

import shared.shape;
import shared.viewed;
import shared.world;

static const float SIDE_OF_A_SQUARE_AS_LARGE = 1.41421356;
static const float LEAST_UP_IN_THE_HAZE = 0.1;
static const float RADIANS_THE_HAZE_GATHERS = 0.4;
public static const float RADIANS_MIRRORED_FOR_AN_ALPHA = 2.0;

public bool showsAPicture()
{
    return frame.skyPicture != NO_TEXTURE;
}

uint pictureReadBy(Reach reach)
{
    float2 size;

    textures[frame.skyPictureFromAfar & BITS_OF_THE_SLOT].GetDimensions(size.x, size.y);

    return reach.level * sqrt(size.x * size.y) >= 1.0 ? frame.skyPictureFromAfar : frame.skyPicture;
}

public Reach reachOverThePicture(float radians)
{
    Reach reach;

    reach.over = 0.0;
    reach.under = 0.0;
    reach.level = radians / (PI * SIDE_OF_A_SQUARE_AS_LARGE);

    return reach;
}

public float3 picturedToward(float3 along, float radians)
{
    float bearing = atan2(along.x, -along.z) / (2.0 * PI);
    float down = acos(clamp(along.y, -1.0, 1.0)) / PI;
    Reach reach = reachOverThePicture(radians);

    return sampled(pictureReadBy(reach), float2(0.5 + bearing - frame.turnsOfThePicture, down), reach).rgb
        * frame.brightnessOfThePicture;
}

public float3 hazeOfThePicture(float3 along)
{
    return picturedToward(
        normalize(float3(along.x, max(along.y, LEAST_UP_IN_THE_HAZE), along.z)),
        RADIANS_THE_HAZE_GATHERS);
}
