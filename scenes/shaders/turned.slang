import laurus;
import grain;

struct Properties
{
    [Colour(0.3, 0.13, 0.05)]
    [Hint("What colour the wood is between its rings")]
    float3 light;

    [Colour(0.07, 0.025, 0.01)]
    [Hint("What colour its rings are")]
    float3 dark;

    [Number(22.0, 4.0, 90.0)]
    [Hint("How many rings a metre")]
    float rings;

    [Number(0.7, 0.0, 1.0)]
    [Hint("How well it is polished")]
    float polish;
};

Surface surfaceAt(Place place, Properties my)
{
    float3 at = varied(place);
    float3 along = at * float3(1.0, 0.35, 1.0);
    float3 bent = at + 0.22 * float3(rough(along * 3.0, 4), 0.0, rough(along * 3.0 + 7.0, 4));
    float grew = length(bent.xz + 0.12) * my.rings;
    float ring = grew + 0.9 * noise(float3(grew * 0.45, 0.0, 3.0)) + 0.35 * rough(along * 12.0, 3);
    float across = frac(ring);
    float late = smoothstep(0.25, 0.92, across) * (1.0 - smoothstep(0.93, 1.0, across));
    float fibres = rough(at * float3(170.0, 5.0, 170.0), 3) * fades(place, 0.02)
        + 0.5 * (1.0 - fades(place, 0.02));
    float seen = lerp(0.45, late, fades(place, 1.5 / my.rings));
    Surface surface = Surface(place);

    surface.colour = lerp(my.light, my.dark, saturate(seen * 0.9 + 0.7 * (fibres - 0.5)));
    surface.roughness = lerp(0.75, 0.16, my.polish) + 0.16 * fibres;

    return surface;
}
