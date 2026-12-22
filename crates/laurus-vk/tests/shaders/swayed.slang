struct Sway
{
    uint from;
    uint into;
    uint corners;
    float by;
    float scale;
};

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> heap;
[[vk::push_constant]] Sway sway;

static const float STEPS = 32767.0;

uint swayed(uint packed)
{
    float across = float(int(packed << 16) >> 16) / STEPS;
    float down = float(int(packed) >> 16) / STEPS;
    int moved = int(round(clamp(across * sway.scale + sway.by, -1.0, 1.0) * STEPS));

    return (uint(moved) & 0xffff) | (uint(int(round(down * sway.scale * STEPS))) << 16);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x >= sway.corners)
    {
        return;
    }

    heap[sway.into + at.x * 2] = swayed(heap[sway.from + at.x * 2]);
    heap[sway.into + at.x * 2 + 1] = heap[sway.from + at.x * 2 + 1];
}
