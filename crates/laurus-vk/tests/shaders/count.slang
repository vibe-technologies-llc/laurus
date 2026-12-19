struct Counted
{
    uint across;
    uint down;
    uint carried;
};

struct Grid
{
    uint width;
};

[[vk::binding(0, 0)]] RWStructuredBuffer<Counted> counted;
[[vk::binding(0, 1)]] StructuredBuffer<uint> carried;
[[vk::push_constant]] Grid grid;

[shader("compute")]
[numthreads(8, 4, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    if (at.x < grid.width)
    {
        counted[at.y * grid.width + at.x].across = at.x;
        counted[at.y * grid.width + at.x].down = at.y;
        counted[at.y * grid.width + at.x].carried = carried[at.x];
    }
}
