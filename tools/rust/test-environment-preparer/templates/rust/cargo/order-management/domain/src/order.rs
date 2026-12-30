use crate::{OrderError, OrderLine, OrderStatus};

#[derive(Clone, Debug)]
pub struct Order {
    pub id: String,
    pub lines: Vec<OrderLine>,
    pub status: OrderStatus,
}

impl Order {
    pub fn new(id: String) -> Self {
        Self {
            id,
            lines: Vec::new(),
            status: OrderStatus::Draft,
        }
    }

    pub fn add_line(&mut self, line: OrderLine) -> Result<(), OrderError> {
        if self.status != OrderStatus::Draft {
            return Err(OrderError::InvalidStatus);
        }

        line.total_cents()?;

        self.lines.push(line);

        Ok(())
    }

    pub fn total_cents(&self) -> Result<u64, OrderError> {
        let mut total = 0_u64;

        for line in &self.lines {
            total = total
                .checked_add(line.total_cents()?)
                .ok_or(OrderError::TotalOverflow)?;
        }

        Ok(total)
    }

    pub fn confirm(&mut self) -> Result<(), OrderError> {
        if self.status != OrderStatus::Draft {
            return Err(OrderError::InvalidStatus);
        }

        if self.lines.is_empty() {
            return Err(OrderError::EmptyOrder);
        }

        self.total_cents()?;

        self.status = OrderStatus::Confirmed;

        Ok(())
    }
}
