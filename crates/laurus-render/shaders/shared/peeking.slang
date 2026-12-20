module peeking;

import shared.display;

public struct Peeking
{
    public Display display;
    public uint2 shown;
    public uint parts;
};

public static const float IS_THERE = 1.0;

public bool meets(float2 position, uint2 shown, uint2 size, out uint2 at)
{
    float2 room = float2(shown);
    float2 wide = float2(size);
    float across = min(room.x / wide.x, room.y / wide.y);
    float2 from = floor((room - wide * across) * 0.5);
    float2 reached = (position - from) / across;

    at = uint2(clamp(reached, 0.0, wide - 1.0));

    return all(reached >= 0.0) && all(reached < wide);
}
