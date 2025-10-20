# Filler docker image

- To build the image `docker build -t filler .`
- To run the container `docker run -v "$(pwd)/solution":/filler/solution -it filler`. This instruction will open a terminal in the container, the directory `solution` will be mounted in the container as well.
- Example of a command in the container `./linux_game_engine -f maps/map01 -p1 linux_robots/bender -p2 linux_robots/terminator`
- Your solution should be inside the `solution` directory so it will be mounted and compiled inside the container and it will be able to be run in the game engine.

## Running your program

1. Build the Docker image: `docker build -t filler .`
2. Start a container with your local solution mounted: `docker run -v "$(pwd)/solution":/filler/solution -it filler`
3. Inside the container, build your bot (only needed when the code changes): `cd solution && cargo build --release`
4. From `/filler`, launch a match against any robot, e.g. `./linux_game_engine -f maps/map01 -p1 solution/target/release/filler -p2 linux_robots/terminator`
5. Inspect the engine output to debug behaviour or iterate on your strategy, then rebuild and rerun as needed.

## Notes

- `Terminator` is a very strong robot so it's optional to beat him.
- For M1 Macs use `m1_robots` and `m1_game_engine`.
