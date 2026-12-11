<!-- `v-tree-checkbox`, ported from resources/views/admin/components/tree/checkbox.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VTreeCheckbox',

    props: ['id', 'label', 'name', 'value'],

    computed: {
        isActive() {
            return this.$parent.has(this.value);
        },
    },

    methods: {
        inputChanged() {
            this.$emit('change-input', {
                id: this.id,
                label: this.label,
                name: this.name,
                value: this.value,
            });
        },
    },
})
</script>

<template>
    <label
        :for="id"
        class="group inline-flex w-max cursor-pointer select-none items-center gap-2.5 p-1.5"
    >
        <input
            type="checkbox"
            :name="[name + '[]']"
            :value="value"
            :id="id"
            class="peer hidden"
            :checked="isActive"
            @change="inputChanged()"
        />

        <span class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl text-gray-300 transition-colors peer-checked:text-blue-600 dark:text-gray-600">
        </span>

        <div class="cursor-pointer text-sm text-gray-600 hover:text-gray-800 dark:text-gray-300 dark:hover:text-white">
            {{ label }}
        </div>
    </label>
</template>
