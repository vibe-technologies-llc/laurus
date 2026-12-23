import laurus;

struct Properties
{
    [Colour(1.0, 1.0, 1.0)] float3 colour;
    [Picture("colour")] Picture colours;
    [Number(0.0, 0.0, 1.0)] float metal;
    [Number(1.0, 0.0, 1.0)] float roughness;
    [Picture("finish")] Picture finish;
    [Number(1.0, 0.0, 4.0)] float relief;
    [Picture("relief")] Picture bumps;
    [Picture("data")] Picture open;
    [Colour(0.0, 0.0, 0.0)] float3 glow;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);
    float4 finish = my.finish.at(place.spot);

    surface.colour = my.colour * place.tint().rgb * my.colours.at(place.spot).rgb;
    surface.metal = my.metal * finish.g;
    surface.roughness = my.roughness * finish.r;
    surface.occlusion = my.open.at(place.spot).r;
    surface.glow = my.glow;

    if (my.bumps.isGiven())
    {
        surface.normal = place.leaned(my.bumps.at(place.spot), my.relief);
    }

    return surface;
}
