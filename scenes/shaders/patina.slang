import laurus;
import grain;

struct Properties
{
    [Colour(0.93, 0.55, 0.4)]
    [Hint("What colour the bare metal is")]
    float3 bare;

    [Colour(0.12, 0.42, 0.33)]
    [Hint("What colour it turns")]
    float3 turned;

    [Number(0.5, 0.0, 1.0)]
    [Hint("How much of it has turned")]
    float age;

    [Number(26.0, 4.0, 80.0)]
    [Hint("How many blows of the hammer a metre")]
    float blows;
};

float height(float3 at, float blows)
{
    float nearest = cells(at * blows).x;

    return nearest * nearest / blows * 0.22;
}

Surface surfaceAt(Place place, Properties my)
{
    float3 at = varied(place);
    float here = height(at, my.blows);
    float3 slope = float3(
        height(at + float3(STEP, 0.0, 0.0), my.blows) - here,
        height(at + float3(0.0, STEP, 0.0), my.blows) - here,
        height(at + float3(0.0, 0.0, STEP), my.blows) - here) / STEP;
    float seam = 1.0 - smoothstep(0.0, 0.3, cells(at * my.blows).y);
    float runs = rough(float3(at.x * 7.0, at.y * 1.6, at.z * 7.0), 5);
    float turned = smoothstep(0.74 - 0.4 * my.age, 0.88 - 0.4 * my.age, runs + seam * 0.22);
    float dull = rough(at * 30.0, 4);
    Surface surface = Surface(place);

    surface.colour = lerp(
        my.bare * lerp(0.75, 1.0, dull),
        my.turned * (0.35 + dull),
        turned);
    surface.metal = 1.0 - turned;
    surface.roughness = lerp(0.14 + 0.22 * dull, 0.88, turned);
    surface.normal = place.leantAgainst(slope * fades(place, 1.0 / my.blows));

    return surface;
}
