package boot.kernel.tasks

class Task(val id: Int, var asleep: Boolean)

class Tasks {
    private val list = mutableListOf<Task>()

    fun spawn(id: Int) {
        list.add(Task(id, true))
    }

    fun wake(id: Int) {
        for (task in list) {
            if (task.id == id) {
                task.asleep = false
            }
        }
    }

    fun runnable(): Int = list.count { !it.asleep }
}
