import laurus;

struct Properties
{
    [Number(2.0, 0.0, 3.0)] float way;
};

float grown(float from)
{
    float now = from;

    while (now < 2.0)
    {
        now = now * 0.5 + 0.25;
    }

    return now;
}

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.colour = float3(0.0, 1.0, 0.0);

    if (my.way < 0.5)
    {
        while (true)
        {
        }
    }
    else if (my.way < 1.5)
    {
        for (uint turn = 0; turn < 1000000000; turn++)
        {
            surface.colour.r += scattered(place.world * float(turn));
        }
    }
    else
    {
        for (uint turn = 0; turn < 1000000; turn++)
        {
            surface.colour.b = grown(surface.colour.b);
        }
    }

    return surface;
}
