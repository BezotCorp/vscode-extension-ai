use order_domain::{Order, OrderError, OrderLine};

#[derive(Default)]
pub struct OrderRepository {
    orders: Vec<Order>,
}

impl OrderRepository {
    pub fn create(&mut self, id: String) -> Result<(), OrderError> {
        if self.find(&id).is_some() {
            return Err(OrderError::DuplicateOrder);
        }

        self.orders.push(Order::new(id));

        Ok(())
    }

    pub fn find(&self, id: &str) -> Option<&Order> {
        self.orders.iter().find(|order| order.id == id)
    }

    pub fn add_line(&mut self, id: &str, line: OrderLine) -> Result<(), OrderError> {
        self.find_mut(id)?.add_line(line)
    }

    pub fn confirm(&mut self, id: &str) -> Result<(), OrderError> {
        self.find_mut(id)?.confirm()
    }

    fn find_mut(&mut self, id: &str) -> Result<&mut Order, OrderError> {
        self.orders
            .iter_mut()
            .find(|order| order.id == id)
            .ok_or(OrderError::UnknownOrder)
    }
}
