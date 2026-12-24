import laurus;
import grain;

struct Properties
{
    [Colour(0.42, 0.17, 0.06)]
    [Hint("What colour the wood is between its fibres")]
    float3 light;

    [Colour(0.12, 0.035, 0.012)]
    [Hint("What colour its fibres are")]
    float3 dark;

    [Number(4.0, 1.0, 12.0)]
    [Hint("How many boards a metre it is laid of")]
    float boards;

    [Number(1.0, 0.0, 1.0)]
    [Hint("How much of it the lacquer covers")]
    float lacquer;

    [Number(0.06, 0.0, 1.0)]
    [Hint("How rough the lacquer is")]
    float brushed;
};

Surface surfaceAt(Place place, Properties my)
{
    float2 at = place.spot.at * my.boards;
    float board = floor(at.y);
    float within = frac(at.y);
    float2 along = float2(at.x * 0.5 + 7.3 * scattered(float3(board, 3.0, 9.0)), at.y);
    float rings = rough(float3(along.x * 0.7, along.y * 6.0, board * 5.0), 4);
    float fibres = noise(float3(along.x * 6.0, along.y * 60.0, board));
    float near = fades(place, 0.02);
    float seam = smoothstep(0.0, 0.025, min(within, 1.0 - within));
    float dark = saturate(1.6 * (rings - 0.35) + 0.5 * (fibres - 0.5) * near);
    Surface surface = Surface(place);

    surface.colour = lerp(my.light, my.dark, dark) * lerp(0.75, 1.1, scattered(float3(board, 1.0, 2.0)));
    surface.colour *= lerp(0.35, 1.0, seam);
    surface.roughness = 0.6 + 0.2 * (fibres - 0.5);
    surface.coat = my.lacquer * lerp(0.4, 1.0, seam);
    surface.coatRoughness = my.brushed;

    return surface;
}
