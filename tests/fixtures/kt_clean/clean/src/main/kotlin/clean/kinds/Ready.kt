package clean.kinds

class Ready private constructor() {
    companion object {
        fun new(): Ready = Ready()
    }
}
