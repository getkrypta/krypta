/**
 * How far signup has got, which decides what happens to the choice between
 * kinds of account: open to change, frozen while one is being made, or gone.
 */
export type SignupStage = "choosing" | "busy" | "chosen"
