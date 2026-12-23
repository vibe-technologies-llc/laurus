import laurus;

struct Properties
{
    [Shared("team")]
    float3 team;

    [Shared("rain")]
    float rain;

    [Number(0.45, 0.0, 1.0)]
    [Hint("How far the paint has worn off")]
    float worn;
};

Surface surfaceAt(Place place, Properties my)
{
    float3 at = place.varied();
    float scuffed = smoothstep(0.02, 0.1, my.worn * 0.9 - rough(at * 3.0, 6));
    float3 wood = lerp(float3(0.12, 0.07, 0.035), float3(0.24, 0.15, 0.08), rough(at * float3(2.0, 30.0, 30.0), 4));
    float3 drop = celled(at * 26.0);
    float beads = my.rain * (1.0 - smoothstep(0.16, 0.3, drop.x)) * step(drop.z, 0.75);
    Surface surface = Surface(place);

    surface.colour = lerp(my.team, wood, scuffed) * lerp(1.0, 0.55, my.rain * scuffed);
    surface.roughness = lerp(lerp(0.5, 0.75, scuffed), 0.14, my.rain * (1.0 - 0.5 * scuffed));
    surface.roughness = lerp(surface.roughness, 0.03, beads);

    return surface;
}
