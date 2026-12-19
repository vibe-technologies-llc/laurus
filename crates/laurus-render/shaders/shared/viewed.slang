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
    public uint turns;
    public uint2 shown;
    public uint2 sizeBefore;
};

[[vk::binding(0, 0)]] public ConstantBuffer<Frame> frame;

public float3 throughPixel(float2 at)
{
    float2 clip = at / float2(frame.size) * 2.0 - 1.0;

    return frame.forward + frame.rightward * clip.x + frame.downward * clip.y;
}

uint placeOf(uint2 pixel)
{
    return frame.turns == 2 ? (pixel.x ^ pixel.y) & 1 : (pixel.x & 1) | ((pixel.y & 1) << 1);
}

public bool hasItsTurn(uint2 pixel)
{
    return frame.turns == 1 || placeOf(pixel) == frame.index % frame.turns;
}

public uint2 pixelWhoseTurnItIs(uint2 thread)
{
    uint now = frame.index % frame.turns;

    switch (frame.turns)
    {
        case 1:
            return thread;
        case 2:
            return uint2(thread.x * 2 + ((thread.y ^ now) & 1), thread.y);
        default:
            return thread * 2 + uint2(now & 1, now >> 1);
    }
}
