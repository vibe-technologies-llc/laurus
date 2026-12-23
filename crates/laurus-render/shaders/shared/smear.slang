module smear;

public static const uint PIXELS_OF_A_TILE = 32;
public static const float SHORTEST_SMEAR = 0.5;

public float2 theLonger(float2 one, float2 other)
{
    return dot(other, other) > dot(one, one) ? other : one;
}
