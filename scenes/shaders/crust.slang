import laurus;
import grain;

struct Properties
{
    [Colour(0.022, 0.019, 0.018)]
    [Hint("What colour the crust is")]
    float3 crust;

    [Number(5.0, 1.0, 20.0)]
    [Hint("How many plates of crust a metre")]
    float plates;

    [Number(9000.0, 0.0, 60000.0)]
    [Hint("How bright it is where it lies open, in nits")]
    float nits;

    [Number(0.03, 0.0, 0.5)]
    [Hint("How fast it stirs")]
    float stirs;
};

Surface surfaceAt(Place place, Properties my)
{
    float3 at = varied(place) * my.plates + float3(0.0, -place.seconds * my.stirs, 0.0);
    float3 bent = warped(at, 0.9);
    float open = cracks(bent);
    float breathes = 0.6 + 0.8 * noise(bent * 0.7 + place.seconds * my.stirs * 4.0);
    float hot = breathes * (1.0 - smoothstep(0.0, 0.16, open));
    float warm = breathes * (1.0 - smoothstep(0.0, 0.5, open));
    float ash = rough(at * 7.0, 4);
    Surface surface = Surface(place);

    surface.colour = my.crust * (0.5 + 1.4 * ash);
    surface.roughness = 0.6 + 0.35 * ash;
    surface.glow = my.nits * (float3(1.0, 0.3, 0.05) * hot * hot + float3(1.0, 0.09, 0.005) * warm * warm * 0.05);

    return surface;
}
