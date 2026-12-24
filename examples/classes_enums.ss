enum Status {
    Ready,
    Running,
    Finished
}

class Player {
    let string name = "Player";
    let int16 health = 100;

    fn damage(int16 amount) {
        this.health = this.health - amount;
    }

    fn show() {
        console.println(this.name + " health: " + str(this.health));
    }
}

let Player player = Player();
let Status state = Status.Ready;
let double speed = 4.5;

player.damage(15);
player.show();
console.println("State: " + str(state));
console.println("Speed: " + str(speed));
