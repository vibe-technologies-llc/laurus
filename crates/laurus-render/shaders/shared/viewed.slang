module viewed;

public struct Frame
{
    public float4x4 clipFromWorld;
    public float4x4 clipFromWorldBefore;
    public float3 forward;
    public float exposure;
    public float3 rightward;
    public float exposureBefore;
    public float3 downward;
    public float angleOfAPixel;
    public float3 movedBy;
    public uint index;
    public float3 towardTheSun;
    public float cosineOfTheSun;
    public float3 sunlight;
    public float solidAngleOfTheSun;
    public uint2 size;
    public float2 jitter;
    public uint lights;
    public uint bounces;
    public uint candidates;
    public float brightest;
    public float haze;
    public float groundReflectance;
};

[[vk::binding(0, 0)]] public ConstantBuffer<Frame> frame;

public float3 throughPixel(float2 at)
{
    float2 clip = at / float2(frame.size) * 2.0 - 1.0;

    return frame.forward + frame.rightward * clip.x + frame.downward * clip.y;
}
