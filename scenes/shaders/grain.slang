import laurus;

public static const float STEP = 0.004;

public float fades(Place place, float metres)
{
    return 1.0 - smoothstep(metres * 0.3, metres, place.metresAcross());
}

public float3 varied(Place place)
{
    return place.own() + float3(place.thing % 97) * 1.7;
}

public float3 warped(float3 at, float by)
{
    return at + by * (float3(rough(at, 3), rough(at + 5.2, 3), rough(at + 9.7, 3)) - 0.5);
}

public float2 cells(float3 at)
{
    float3 cell = floor(at);
    float nearest = 8.0;
    float next = 8.0;

    for (int z = -1; z <= 1; z++)
    {
        for (int y = -1; y <= 1; y++)
        {
            for (int x = -1; x <= 1; x++)
            {
                float3 beside = cell + float3(x, y, z);
                float3 stands = beside + float3(
                    scattered(beside),
                    scattered(beside + 41.0),
                    scattered(beside + 83.0));
                float far = length(stands - at);

                next = min(next, max(far, nearest));
                nearest = min(nearest, far);
            }
        }
    }

    return float2(nearest, next - nearest);
}

public float cracks(float3 at)
{
    return cells(at).y;
}
