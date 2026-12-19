module chance;

static const uint MULTIPLIER = 747796405u;
static const uint INCREMENT = 2891336453u;
static const float ONE_STEP = 2.3283064365386963e-10;
public static const float JUST_BELOW_ONE = 0.99999994;

uint scrambled(uint state)
{
    uint word = ((state >> ((state >> 28) + 4)) ^ state) * 277803737u;

    return (word >> 22) ^ word;
}

public struct Chance
{
    uint state;

    public static Chance of(uint2 pixel, uint frame, uint stream)
    {
        Chance chance;

        chance.state = scrambled(pixel.x + scrambled(pixel.y + scrambled(frame + scrambled(stream))));

        return chance;
    }

    [mutating]
    public float one()
    {
        state = state * MULTIPLIER + INCREMENT;

        return min(float(scrambled(state)) * ONE_STEP, JUST_BELOW_ONE);
    }

    [mutating]
    public float2 two()
    {
        float first = one();

        return float2(first, one());
    }
};
