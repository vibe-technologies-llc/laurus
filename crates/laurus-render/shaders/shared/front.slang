module front;

static const float JUST_IN_FRONT = 0.01;

public int2 tracedFor(float2 at, float2 jitter, uint2 size)
{
    return clamp(int2(floor(at + jitter)), int2(0), int2(size) - 1);
}

public int2 frontAbout(Texture2D<float> away, int2 pixel, uint2 size)
{
    float nearest = away[pixel];
    int2 front = pixel;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 from = clamp(pixel + int2(x, y), int2(0), int2(size) - 1);
            float far = away[from];

            if (far > 0.0 && (nearest <= 0.0 || far < nearest * (1.0 - JUST_IN_FRONT)))
            {
                nearest = far;
                front = from;
            }
        }
    }

    return front;
}
