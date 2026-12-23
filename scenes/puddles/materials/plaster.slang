import laurus;

struct Properties
{
    [Shared("rain")]
    [Hint("How much rain has run down it")]
    float rain;

    [Colour(0.42, 0.3, 0.2)]
    [Hint("What colour it is where it is dry")]
    float3 plaster;
};

Surface surfaceAt(Place place, Properties my)
{
    float3 at = place.world;
    float patches = rough(at * 1.6, 5);
    float grit = grained(at * 40.0, 3, place.metresAcross() * 40.0);
    float runs = rough(at * float3(5.0, 0.35, 5.0), 4);
    float reaches = at.y * 0.16 + runs * 0.75;
    float wet = smoothstep(0.0, 0.16, my.rain * 1.25 - reaches);
    Surface surface = Surface(place);

    surface.colour = my.plaster * (0.62 + 0.5 * patches) * (0.85 + 0.3 * grit) * lerp(1.0, 0.36, wet);
    surface.roughness = lerp(0.92, 0.3, wet);
    surface.normal = place.raisedBy(patches, rough(place.stepped(0).world * 1.6, 5), rough(place.stepped(1).world * 1.6, 5), 0.03);

    return surface;
}
