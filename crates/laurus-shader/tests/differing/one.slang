struct Shared
{
    float4 colour;
};

[[vk::binding(0, 0)]] ConstantBuffer<Shared> shared;

[shader("fragment")]
float4 fragmentMain() : SV_Target0
{
    return shared.colour;
}
