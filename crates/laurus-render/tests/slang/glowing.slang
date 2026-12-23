import laurus;

struct Properties
{
    [Picture("colour")] Picture shines;
    [Number(1.0, 0.0, 1000.0)] float nits;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.colour = 0.0;
    surface.reflectance = 0.0;
    surface.glow = my.shines.at(place.spot).rgb * my.nits;

    return surface;
}
