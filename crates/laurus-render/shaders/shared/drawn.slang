module drawn;

public static const float4 DRAWN_NOWHERE = float4(2.0, 2.0, 2.0, 1.0);

public struct Drawing
{
    public uint placings;
};

[[vk::binding(5, 0)]] StructuredBuffer<uint> listed;
[[vk::push_constant]] Drawing drawing;

public uint instanceDrawn(uint number)
{
    return number < drawing.placings ? number : listed[number - drawing.placings];
}
