import laurus;

struct Properties
{
    [Number(64.0, 1.0, 256.0)] float layers;
};

float height(float2 at)
{
    return 0.5 + 0.2 * sin(at.x * 40.0) * sin(at.y * 40.0);
}

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);
    float2 along = place.world.xy + place.world.z;
    float depth = 0.0;

    while (depth < 1.0)
    {
        float found = 0.0;

        for (uint octave = 1; octave <= 4; octave++)
        {
            found += height((along + place.fromTheEye.xy * depth * 0.02) * float(octave)) * 0.25;
        }

        if (1.0 - found < depth)
        {
            break;
        }

        depth += 1.0 / my.layers;
    }

    surface.colour = float3(0.02, 0.1 * depth, 0.02);

    return surface;
}
