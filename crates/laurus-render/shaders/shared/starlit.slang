module starlit;

import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.stars;
import shared.viewed;

float3 turnedWithTheStars(float3 along)
{
    float2 by = frame.starsTurned;

    return float3(along.x * by.x - along.z * by.y, along.y, along.x * by.y + along.z * by.x);
}

public float3 starsSeen(float3 along, float angleOfAPixel)
{
    if (frame.showsStars == 0 || isOnTheMoon(along))
    {
        return 0.0;
    }

    float passed = skyToward(along).a;

    if (passed <= 0.0)
    {
        return 0.0;
    }

    return passed * starsToward(
        turnedWithTheStars(along),
        turnedWithTheStars(frame.forward),
        angleOfAPixel,
        frame.warmStar,
        frame.coolStar);
}

public float3 beyondTheAir(float3 along)
{
    float3 sky = skyToward(along).rgb + sunToward(0.0, along);

    return (frame.clouds.there != 0 ? skyPastTheClouds(along, sky) : sky)
        + starsSeen(along, frame.angleOfAPixel);
}
