import shared.lighting;

struct View
{
    float4x4 clipFromWorld;
    float3x4 worldFromObject;
    float3 cameraPosition;
    uint2 size;
    bool flipped;
    int16_t bias;
    double time;
    Light sun;
    float weights[5];
};

struct Tint
{
    float4 colour;
    uint texture;
};

[[vk::binding(0, 0)]] ConstantBuffer<View> view;
[[vk::binding(1, 0)]] Texture2D<float4> textures[];
[[vk::binding(2, 0)]] SamplerState smooth;
[[vk::binding(0, 1)]] StructuredBuffer<Light> lights;
[[vk::push_constant]] Tint tint;

struct Varying
{
    float4 position : SV_Position;
    float2 at : TEXCOORD0;
};

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    Varying varying;
    float2 at = float2((index << 1) & 2, index & 2);

    varying.at = at;
    varying.position = mul(view.clipFromWorld, float4(at * 2.0 - 1.0, 0.0, 1.0));

    return varying;
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target0
{
    float3 normal = mul(view.worldFromObject, float4(0.0, 0.0, 1.0, 0.0));
    float3 light = lit(view.sun, normal) + lit(lights[0], normal) * view.weights[2];
    float4 texel = textures[tint.texture].Sample(smooth, varying.at);
    float sign = view.flipped ? -1.0 : 1.0;

    return texel * tint.colour * float4(light * sign + view.cameraPosition * float(view.bias + view.size.x), float(view.time));
}
