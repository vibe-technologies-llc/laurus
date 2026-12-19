module hiding;

static const float SHARE_OF_THE_WAY_FORGIVEN = 0.01;
static const float METRES_FORGIVEN = 0.05;

public float leastThatHidesNothing(float ahead)
{
    return ahead * (1.0 - SHARE_OF_THE_WAY_FORGIVEN) - METRES_FORGIVEN;
}
