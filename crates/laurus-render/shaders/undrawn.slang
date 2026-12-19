import shared.strewing;

[[vk::binding(0, 0)]] StructuredBuffer<Drawn> asked;
[[vk::binding(1, 0)]] RWStructuredBuffer<Drawn> drawn;

struct Blanking
{
    uint count;
};

[[vk::push_constant]] Blanking blanking;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x < blanking.count)
    {
        drawn[at.x] = asked[at.x];
    }
}
