import laurus;

struct Properties
{
    [Picture("colour")] Picture holes;
    [Number(0.0, 0.0, 1.0)] float letting;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.colour = 0.8;
    surface.roughness = 1.0;
    surface.reflectance = 0.0;
    surface.alpha = step(0.5, my.holes.at(place.spot).a);
    surface.letsThrough = my.letting;

    return surface;
}
