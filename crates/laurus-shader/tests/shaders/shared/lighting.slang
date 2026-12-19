module lighting;

public struct Light
{
    public float3 position;
    public float radius;
    public float3 colour;
    public uint flags;
};

public float3 lit(Light light, float3 normal)
{
    return light.colour * max(dot(normal, normalize(light.position)), 0.0);
}
