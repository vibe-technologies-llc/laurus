module drawn;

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
