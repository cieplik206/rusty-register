<!-- `v-quantity-changer`, ported from resources/views/admin/components/quantity-changer/index.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VQuantityChanger',
    props:['name', 'value'],

    data() {
        return  {
            quantity: this.value,
        }
    },

    watch: {
        value() {
            this.quantity = this.value;
        },
    },

    methods: {
        increase() {
            this.$emit('change', ++this.quantity);
        },

        decrease() {
            if (this.quantity > 1) {
                this.quantity -= 1;

                this.$emit('change', this.quantity);
            }
        },
    }
})
</script>

<template>
    <div>
        <span
            class="cursor-pointer text-2xl dark:text-gray-300"
            @click="decrease"
        >
            -
        </span>

        <p class="w-2.5 select-none text-center dark:text-gray-300">
            {{ quantity }}
        </p>

        <span
            class="cursor-pointer text-2xl dark:text-gray-300"
            @click="increase"
        >
            +
        </span>

        <v-field
            type="hidden"
            :name="name"
            v-model="quantity"
        ></v-field>
    </div>
</template>
